import { ReactNode } from "react";

interface PageHeaderProps {
  icon: ReactNode;
  title: string;
  children?: ReactNode;
}

export function PageHeader({ icon, title, children }: PageHeaderProps) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <h1 className="text-2xl font-bold text-white flex items-center gap-3">
        <span className="text-stone-400 [&_svg]:w-6 [&_svg]:h-6">{icon}</span>
        {title}
      </h1>
      {children}
    </div>
  );
}
