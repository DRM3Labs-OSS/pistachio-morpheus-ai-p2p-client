interface Props {
  version?: string;
}

export function Footer({ version }: Props) {
  return (
    <div className="mt-auto pt-8 pb-4 border-t border-stone-700 text-center text-xs">
      <a href="https://drm3.network" target="_blank" rel="noopener noreferrer">
        <img
          src="/logos/pistachio-icon-128.png"
          alt="Pistachio"
          className="mx-auto mb-2 rounded-xl"
          style={{ width: 44, height: 44 }}
        />
      </a>
      <p className="text-stone-100 font-medium">
        Pistachio {version ? `v${version}` : ""} &copy; 2026 DRM3 Labs Corp.
      </p>
      <p className="text-stone-300 mt-1 text-[11px] leading-relaxed">
        Non-custodial. Your keys stay on your device. Software provided "as is"
        without warranty. Not financial advice.
      </p>
    </div>
  );
}
