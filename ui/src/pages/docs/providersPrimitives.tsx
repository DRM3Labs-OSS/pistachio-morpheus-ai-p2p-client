import { Card, CardContent } from "../../components/Card";

export function Section({
  title,
  children,
}: {
  title: string;
  children: React.ReactNode;
}) {
  return (
    <Card>
      <CardContent>
        <h2 className="text-base font-semibold text-stone-100 mb-3">{title}</h2>
        {children}
      </CardContent>
    </Card>
  );
}

export function Bullet({ children }: { children: React.ReactNode }) {
  return (
    <li className="text-sm text-stone-200 flex items-start gap-2">
      <span className="text-green-500 mt-0.5 shrink-0">*</span>
      <span>{children}</span>
    </li>
  );
}

export function Warning({ children }: { children: React.ReactNode }) {
  return (
    <li className="text-sm text-amber-300/90 flex items-start gap-2">
      <span className="text-amber-400 mt-0.5 shrink-0">!</span>
      <span>{children}</span>
    </li>
  );
}

export function Limit({ children }: { children: React.ReactNode }) {
  return (
    <li className="text-sm text-red-300/80 flex items-start gap-2">
      <span className="text-red-400 mt-0.5 shrink-0">x</span>
      <span>{children}</span>
    </li>
  );
}
