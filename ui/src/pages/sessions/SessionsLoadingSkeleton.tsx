/**
 * SessionsLoadingSkeleton - Placeholder UI shown while sessions data is loading.
 */

export function SessionsLoadingSkeleton() {
  return (
    <div className="space-y-4 p-4">
      <div className="flex items-center justify-between">
        <div className="h-7 w-32 bg-stone-700/60 rounded animate-pulse" />
        <div className="h-8 w-28 bg-stone-700/60 rounded-lg animate-pulse" />
      </div>
      {[1, 2, 3].map((i) => (
        <div
          key={i}
          className="bg-stone-800/50 border border-stone-700/50 rounded-lg p-4 space-y-3"
        >
          <div className="flex items-center justify-between">
            <div className="h-5 w-40 bg-stone-700/40 rounded animate-pulse" />
            <div className="h-5 w-20 bg-stone-700/40 rounded animate-pulse" />
          </div>
          <div className="h-3 w-full bg-stone-700/30 rounded animate-pulse" />
        </div>
      ))}
    </div>
  );
}
