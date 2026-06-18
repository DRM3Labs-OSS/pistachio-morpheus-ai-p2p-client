interface TableProps {
  children: React.ReactNode;
  className?: string;
}

export function Table({ children, className = "" }: TableProps) {
  return (
    <div className={`overflow-x-auto ${className}`}>
      <table className="w-full">{children}</table>
    </div>
  );
}

export function TableHead({ children }: { children: React.ReactNode }) {
  return (
    <thead>
      <tr className="border-b border-stone-700">{children}</tr>
    </thead>
  );
}

export function TableHeader({ children, className = "" }: TableProps) {
  return (
    <th
      className={`px-4 py-3 text-left text-xs font-medium text-stone-400 uppercase tracking-wider ${className}`}
    >
      {children}
    </th>
  );
}

export function TableBody({ children }: { children: React.ReactNode }) {
  return <tbody className="divide-y divide-stone-700">{children}</tbody>;
}

interface TableRowProps extends TableProps {
  onClick?: () => void;
}

export function TableRow({ children, className = "", onClick }: TableRowProps) {
  return (
    <tr
      className={`hover:bg-stone-700/30 transition-colors ${onClick ? "cursor-pointer" : ""} ${className}`}
      onClick={onClick}
    >
      {children}
    </tr>
  );
}

export function TableCell({ children, className = "" }: TableProps) {
  return (
    <td className={`px-4 py-3 text-sm text-stone-300 ${className}`}>
      {children}
    </td>
  );
}
