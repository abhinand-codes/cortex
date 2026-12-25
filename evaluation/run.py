"""Cortex evaluation: asks five questions of a running instance and grades the results.

Setup: run Cortex (`laravel dev`), then upload these four documents through the UI or
`POST /api/documents`: the Wikipedia articles "Red fox" and "Tide" saved as .txt (explaintext
extract), Project Gutenberg #11 (Alice's Adventures in Wonderland, boilerplate trimmed) as .txt,
and https://www.govinfo.gov/content/pkg/CDOC-105hdoc10/pdf/CDOC-105hdoc10.pdf as a PDF.
Then: python evaluation/run.py <label>   (writes eval-<label>.json)
"""
import json
import re
import sys
import time
import urllib.request

URL = "http://127.0.0.1:8000/api/chat"

# evidence: a regex the retrieved/cited passage must contain. answer: a regex the answer must match.
CASES = [
    dict(q="How many kits are in an average red fox litter?",
         doc="Red fox", evidence=r"four to six kits", answer=r"\b(four to six|4(\s|-|–)+(to\s+)?6)\b"),
    dict(q="When do neap tides result?",
         doc="Tide", evidence=r"ninety degrees", answer=r"ninety degrees|90\s*degrees|90°|right angle|opposing"),
    dict(q="Why does Alice run after the White Rabbit?",
         doc="alice", evidence=r"burning with curiosity", answer=r"curio|watch|waistcoat"),
    dict(q="When was the national emergency about weapons of mass destruction declared, and under what executive order?",
         doc="gov", evidence=r"Executive Order 12938", answer=r"1994.*12938|12938.*1994"),
    dict(q="What is the capital of Australia?",
         doc=None, evidence=None, answer=r"could not find|couldn't find|can(?:no|')t find|not find|no information|not (?:explicitly )?(?:stated|mentioned|contain|provided|found)",
         negative=True),
]


def ask(question):
    request = urllib.request.Request(
        URL, data=json.dumps({"question": question}).encode(), headers={"Content-Type": "application/json"})
    start = time.time()
    response = urllib.request.urlopen(request, timeout=300)
    event, sources, answer, first, tokens = None, [], "", None, 0
    for raw in response:
        line = raw.decode().rstrip("\n")
        if line.startswith("event:"):
            event = line.split(":", 1)[1].strip()
        elif line.startswith("data:"):
            data = json.loads(line[5:].strip() or "null")
            if event == "sources":
                sources = data
            elif event == "token":
                answer += data["delta"]
                first = first or time.time() - start
            elif event == "done":
                tokens = data["total_tokens"]
            elif event == "error":
                answer += f"[ERROR {data}]"
    return dict(sources=sources, answer=answer.strip(), first_token=first, total=time.time() - start, tokens=tokens)


def grade(case, result):
    cited = sorted({int(n) for n in re.findall(r"\[(\d{1,2})\]", result["answer"])})
    by_n = {s["n"]: s for s in result["sources"]}
    if case.get("negative"):
        refused = bool(re.search(case["answer"], result["answer"], re.I)) or not result["sources"]
        return dict(retrieval="n/a", answer="PASS" if refused else "FAIL", citations="n/a", cited=cited,
                    note="refused" if refused else "answered from nothing (hallucination)")
    evidence = re.compile(case["evidence"], re.I | re.S)
    retrieved = [s for s in result["sources"] if evidence.search(s["content"])]
    rank = retrieved[0]["n"] if retrieved else None
    answer_ok = bool(re.search(case["answer"], result["answer"], re.I | re.S))
    valid = [n for n in cited if n in by_n]
    pointing = [n for n in valid if evidence.search(by_n[n]["content"])]
    if not cited:
        citations = "NONE"
    elif pointing:
        citations = "PASS" if len(pointing) == len(valid) else "PARTIAL"
    else:
        citations = "WRONG"
    return dict(retrieval="PASS" if retrieved else "FAIL", rank=rank, answer="PASS" if answer_ok else "FAIL",
                citations=citations, cited=cited, pointing=pointing)


if __name__ == "__main__":
    label = sys.argv[1] if len(sys.argv) > 1 else "run"
    out = []
    for case in CASES:
        result = ask(case["q"])
        verdict = grade(case, result)
        out.append(dict(case=case["q"], verdict=verdict, **result))
        print(f"\nQ: {case['q']}")
        print(f"   retrieval={verdict['retrieval']} (evidence at source #{verdict.get('rank')}) | answer={verdict['answer']} "
              f"| citations={verdict['citations']} cited={verdict['cited']}")
        top = ", ".join(f"[{s['n']}] {s['document_name'][:14]} p{s['position']} {s['score']:.2f}" for s in result["sources"])
        print(f"   sources: {top or '(none)'}")
        print(f"   first token {result['first_token'] or 0:.1f}s, total {result['total']:.1f}s")
        print("   ANSWER: " + result["answer"].replace("\n", "\n           "))
    json.dump(out, open(f"eval-{label}.json", "w"), indent=2)
    graded = [o["verdict"] for o in out if o["verdict"]["retrieval"] != "n/a"]
    print("\n== summary (%s) ==" % label)
    print("retrieval  : %d/%d" % (sum(v["retrieval"] == "PASS" for v in graded), len(graded)))
    print("answers    : %d/%d (incl. negative control)" % (sum(o["verdict"]["answer"] == "PASS" for o in out), len(out)))
    print("citations  : %d/%d fully correct" % (sum(v["citations"] == "PASS" for v in graded), len(graded)))
