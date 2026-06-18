import { useState, useEffect, useRef } from "react";

export function useLiveClock(serverEpoch: number | undefined): string {
  const offsetRef = useRef(0);
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (serverEpoch) offsetRef.current = serverEpoch * 1000 - Date.now();
  }, [serverEpoch]);
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);
  if (!serverEpoch) return "";
  return new Date(now + offsetRef.current).toLocaleTimeString();
}
