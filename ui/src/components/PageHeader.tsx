import { ReactNode } from "react";

interface PageHeaderProps {
  icon: ReactNode;
  title: string;
  children?: ReactNode;
}

export function PageHeader({ icon, title, children }: PageHeaderProps) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <h1 className="text-xl sm:text-2xl font-semibold tracking-tight text-white flex items-center gap-3">
        <span className="w-9 h-9 rounded-md bg-stone-800/90 border border-stone-700/80 shadow-[inset_0_1px_0_rgba(255,255,255,0.04)] text-green-400 flex items-center justify-center [&_svg]:w-5 [&_svg]:h-5">
          {icon}
        </span>
        {title}
      </h1>
      {children}
    </div>
  );
}
