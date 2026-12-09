import { SUPPORT_CONFIG } from "../config/support.js";

function ChaiGlassIcon({ className = "h-4 w-4" }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      <path d="M8 3c0 1.2 1 1.8 1 3" />
      <path d="M12 2.5c0 1.2 1 1.8 1 3" />
      <path d="M16 3c0 1.2 1 1.8 1 3" />
      <path d="M6.5 8h11l-1.3 11.5a1.5 1.5 0 0 1-1.5 1.3H9.3a1.5 1.5 0 0 1-1.5-1.3L6.5 8Z" />
      <path d="M7.3 13h9.4" />
      <path d="M10.5 8v12.5" />
      <path d="M13.5 8v12.5" />
    </svg>
  );
}

export default function BuyMeAChaiButton({ variant = "pill" }) {
  if (variant === "subtle") {
    return (
      <a
        href={SUPPORT_CONFIG.buyMeAChaiUrl}
        target="_blank"
        rel="noopener noreferrer"
        className="inline-flex items-center gap-1.5 text-xs font-semibold text-[#FFC436] hover:underline"
      >
        <ChaiGlassIcon className="h-3.5 w-3.5" />
        <span>Buy me a chai</span>
        <span aria-hidden="true">↗</span>
      </a>
    );
  }

  return (
    <a
      href={SUPPORT_CONFIG.buyMeAChaiUrl}
      target="_blank"
      rel="noopener noreferrer"
      className="inline-flex items-center gap-2 rounded-full bg-[#FFC436] px-4 py-2 text-sm font-bold text-[#18181B] shadow-md shadow-amber-500/10 transition-all hover:scale-[1.03] hover:bg-[#FBBF24] active:scale-[0.98]"
    >
      <ChaiGlassIcon className="h-4 w-4" />
      <span>Buy me a chai</span>
      <span className="text-xs" aria-hidden="true">
        ↗
      </span>
    </a>
  );
}
