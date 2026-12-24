import { createContext, useContext } from 'react';
import type { StatusState } from '@/hooks/useStatus';

export const StatusContext = createContext<StatusState>({ status: null, offline: false, refresh: () => {} });

/** The engine status the shell is already polling, shared so pages never poll it again. */
export function useEngine(): StatusState {
    return useContext(StatusContext);
}
