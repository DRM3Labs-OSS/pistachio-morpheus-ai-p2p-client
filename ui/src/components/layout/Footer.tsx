interface Props {
  version?: string;
}

export function Footer({ version }: Props) {
  return (
    <div className="mt-auto pt-8 pb-4 border-t border-stone-700 text-center text-xs">
      <a href="https://drm3.network" target="_blank" rel="noopener noreferrer">
        <img
          src="/logos/drm3-icon-transparent-white-consumer-128.png"
          alt="DRM3"
          className="mx-auto mb-2"
          style={{ width: 48, height: 48 }}
        />
      </a>
      <p className="text-stone-100 font-medium">
        Pistachio {version ? `v${version}` : ""} &copy; 2026 DRM3 Labs Corp.
      </p>
      <p className="text-stone-300 mt-1 text-[11px] leading-relaxed">
        Non-custodial. Your keys stay on your device. Alpha software provided "as
        is" without warranty. Not financial advice.
      </p>
    </div>
  );
}
