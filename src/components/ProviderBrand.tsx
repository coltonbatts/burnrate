import { useId, type CSSProperties } from "react";

export interface ProviderBrandTheme {
  accent: string;
  accentInk: string;
  headerBg: string;
  headerBorder: string;
  iconBg: string;
  iconBorder: string;
  iconGlow: string;
  ambientGlow: string;
  railBackground: string;
  topBarBackground: string;
  safeBarFill: string;
  safeBarGlow: string;
  safePctInk: string;
  pill7dBg: string;
  pill7dBorder: string;
  pill7dInk: string;
  brandTag: string;
}

export function getProviderBrand(provider: string): ProviderBrandTheme {
  switch (provider.toLowerCase()) {
    case "codex":
      return {
        accent: "var(--brand-codex)",
        accentInk: "var(--brand-codex-ink)",
        headerBg: "var(--brand-codex-tint)",
        headerBorder: "var(--brand-codex-border)",
        iconBg: "linear-gradient(135deg, #12b88f 0%, #0d8c6d 100%)",
        iconBorder: "rgba(255, 255, 255, 0.35)",
        iconGlow: "0 4px 14px -2px var(--brand-codex-glow)",
        ambientGlow:
          "radial-gradient(circle at 0% 0%, rgba(16, 163, 127, 0.20) 0%, transparent 56%)",
        railBackground: "linear-gradient(180deg, #19c39a 0%, #0e8b6c 100%)",
        topBarBackground: "linear-gradient(90deg, #19c39a 0%, #0e8b6c 100%)",
        safeBarFill: "linear-gradient(90deg, #0d9473 0%, #19c39a 100%)",
        safeBarGlow: "0 0 12px -1px var(--brand-codex-glow)",
        safePctInk: "var(--brand-codex-ink)",
        pill7dBg: "var(--brand-codex-tint)",
        pill7dBorder: "var(--brand-codex-border)",
        pill7dInk: "var(--brand-codex-ink)",
        brandTag: "ChatGPT",
      };
    case "antigravity":
    case "gemini":
      return {
        accent: "var(--brand-google-blue)",
        accentInk: "var(--brand-google-blue-ink)",
        headerBg: "var(--brand-google-tint)",
        headerBorder: "var(--brand-google-border)",
        iconBg: "rgba(255, 255, 255, 0.92)",
        iconBorder: "var(--brand-google-border)",
        iconGlow: "0 4px 14px -2px var(--brand-google-glow)",
        ambientGlow:
          "radial-gradient(circle at 0% 0%, rgba(66, 133, 244, 0.20) 0%, rgba(52, 168, 83, 0.08) 38%, transparent 62%)",
        railBackground:
          "linear-gradient(180deg, #4285F4 0% 25%, #EA4335 25% 50%, #FBBC05 50% 75%, #34A853 75% 100%)",
        topBarBackground:
          "linear-gradient(90deg, #4285F4 0% 25%, #EA4335 25% 50%, #FBBC05 50% 75%, #34A853 75% 100%)",
        safeBarFill:
          "linear-gradient(90deg, #4285F4 0%, #34A853 100%)",
        safeBarGlow: "0 0 12px -1px var(--brand-google-glow)",
        safePctInk: "var(--brand-google-blue-ink)",
        pill7dBg: "var(--brand-google-tint)",
        pill7dBorder: "var(--brand-google-border)",
        pill7dInk: "var(--brand-google-blue-ink)",
        brandTag: "Google",
      };
    case "claude":
      return {
        accent: "var(--brand-claude)",
        accentInk: "var(--brand-claude-ink)",
        headerBg: "var(--brand-claude-tint)",
        headerBorder: "var(--brand-claude-border)",
        iconBg: "linear-gradient(135deg, #e68868 0%, #c8613f 100%)",
        iconBorder: "rgba(255, 255, 255, 0.35)",
        iconGlow: "0 4px 14px -2px var(--brand-claude-glow)",
        ambientGlow:
          "radial-gradient(circle at 0% 0%, rgba(217, 119, 87, 0.22) 0%, transparent 56%)",
        railBackground: "linear-gradient(180deg, #e68868 0%, #c8613f 100%)",
        topBarBackground: "linear-gradient(90deg, #e68868 0%, #c8613f 100%)",
        safeBarFill: "linear-gradient(90deg, #c8613f 0%, #eb9475 100%)",
        safeBarGlow: "0 0 12px -1px var(--brand-claude-glow)",
        safePctInk: "var(--brand-claude-ink)",
        pill7dBg: "var(--brand-claude-tint)",
        pill7dBorder: "var(--brand-claude-border)",
        pill7dInk: "var(--brand-claude-ink)",
        brandTag: "Anthropic",
      };
    default:
      return {
        accent: "var(--provider-other)",
        accentInk: "var(--provider-other)",
        headerBg: "var(--bg-inset)",
        headerBorder: "var(--border)",
        iconBg: "linear-gradient(135deg, #8b5cf6 0%, #6d28d9 100%)",
        iconBorder: "rgba(255, 255, 255, 0.3)",
        iconGlow: "0 4px 14px -2px var(--provider-other-glow)",
        ambientGlow:
          "radial-gradient(circle at 0% 0%, rgba(124, 58, 237, 0.18) 0%, transparent 56%)",
        railBackground: "var(--provider-other)",
        topBarBackground: "var(--provider-other)",
        safeBarFill: "linear-gradient(90deg, #6d28d9 0%, #a78bfa 100%)",
        safeBarGlow: "0 0 12px -1px var(--provider-other-glow)",
        safePctInk: "var(--ink)",
        pill7dBg: "var(--accent-blue-tint)",
        pill7dBorder: "var(--border)",
        pill7dInk: "var(--ink)",
        brandTag: "AI",
      };
  }
}

interface ProviderIconProps {
  provider: string;
  size?: number;
  style?: CSSProperties;
}

export function ProviderIcon({ provider, size = 14, style }: ProviderIconProps) {
  const key = provider.toLowerCase();
  const uid = useId().replace(/:/g, "");

  // OpenAI / ChatGPT knot mark
  if (key === "codex") {
    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        aria-hidden="true"
        style={style}
      >
        <path
          fill="#ffffff"
          d="M22.282 9.821a5.985 5.985 0 0 0-.516-4.91 6.046 6.046 0 0 0-6.51-2.9A6.065 6.065 0 0 0 4.981 4.18a5.985 5.985 0 0 0-3.998 2.9 6.046 6.046 0 0 0 .743 7.097 5.98 5.98 0 0 0 .51 4.911 6.051 6.051 0 0 0 6.515 2.9A5.985 5.985 0 0 0 13.26 24a6.056 6.056 0 0 0 5.772-4.206 5.99 5.99 0 0 0 3.997-2.9 6.056 6.056 0 0 0-.747-7.073zM13.26 22.43a4.476 4.476 0 0 1-2.876-1.04l.141-.081 4.779-2.758a.795.795 0 0 0 .392-.681v-6.737l2.02 1.168a.071.071 0 0 1 .038.052v5.583a4.504 4.504 0 0 1-4.494 4.494zM3.6 18.304a4.47 4.47 0 0 1-.535-3.014l.142.085 4.783 2.759a.771.771 0 0 0 .78 0l5.843-3.369v2.332a.08.08 0 0 1-.033.062L9.74 19.95a4.5 4.5 0 0 1-6.14-1.646zM2.34 7.896a4.485 4.485 0 0 1 2.366-1.973V11.6a.766.766 0 0 0 .388.676l5.815 3.355-2.02 1.168a.076.076 0 0 1-.071 0l-4.83-2.786A4.504 4.504 0 0 1 2.34 7.872zm16.597 3.855l-5.833-3.387L15.119 7.2a.076.076 0 0 1 .071 0l4.83 2.791a4.494 4.494 0 0 1-.676 8.105v-5.678a.79.79 0 0 0-.407-.667zm2.01-3.023l-.141-.085-4.774-2.782a.776.776 0 0 0-.785 0L9.409 9.23V6.897a.066.066 0 0 1 .028-.061l4.83-2.787a4.5 4.5 0 0 1 6.68 4.66zm-12.64 4.135l-2.02-1.164a.08.08 0 0 1-.038-.057V6.075a4.5 4.5 0 0 1 7.375-3.453l-.142.08L8.704 5.46a.795.795 0 0 0-.393.681zm1.097-2.365l2.602-1.5 2.607 1.5v2.999l-2.597 1.5-2.607-1.5z"
        />
      </svg>
    );
  }

  // Official Google Gemini 4-color sparkle icon
  if (key === "antigravity" || key === "gemini") {
    const maskId = `gem-mask-${uid}`;
    const starPath =
      "M32.447 0c.68 0 1.273.465 1.439 1.125a39 39 0 0 0 1.999 5.905q3.23 7.5 8.854 13.125q5.626 5.626 13.125 8.855a39 39 0 0 0 5.906 1.999c.66.166 1.124.758 1.124 1.438s-.464 1.273-1.125 1.439a39 39 0 0 0-5.905 1.999q-7.5 3.23-13.125 8.854q-5.625 5.626-8.854 13.125a39 39 0 0 0-2 5.906a1.485 1.485 0 0 1-1.438 1.124c-.68 0-1.272-.464-1.438-1.125a39 39 0 0 0-2-5.905q-3.227-7.5-8.854-13.125q-5.625-5.625-13.125-8.854a39 39 0 0 0-5.905-2A1.485 1.485 0 0 1 0 32.448c0-.68.465-1.272 1.125-1.438a39 39 0 0 0 5.905-2q7.5-3.228 13.125-8.854q5.626-5.624 8.855-13.125a39 39 0 0 0 1.999-5.905A1.485 1.485 0 0 1 32.447 0";

    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 65 65"
        fill="none"
        aria-hidden="true"
        style={style}
      >
        <defs>
          <clipPath id={maskId}>
            <path d={starPath} />
          </clipPath>
          <filter id={`gem-b1-${uid}`} x="-60%" y="-60%" width="220%" height="220%">
            <feGaussianBlur stdDeviation="8" />
          </filter>
          <filter id={`gem-b2-${uid}`} x="-60%" y="-60%" width="220%" height="220%">
            <feGaussianBlur stdDeviation="6" />
          </filter>
        </defs>
        <g clipPath={`url(#${maskId})`}>
          <rect width="65" height="65" fill="#3186ff" />
          <ellipse cx="27.4" cy="2.6" rx="18.7" ry="19.1" fill="#fc413d" filter={`url(#gem-b1-${uid})`} />
          <ellipse cx="4.5" cy="24" rx="18" ry="20" fill="#fbbc04" filter={`url(#gem-b1-${uid})`} />
          <ellipse cx="16" cy="56" rx="20" ry="20" fill="#00b95c" filter={`url(#gem-b1-${uid})`} />
          <ellipse cx="52" cy="30" rx="20" ry="20" fill="#3186ff" filter={`url(#gem-b2-${uid})`} />
          <ellipse cx="12" cy="46" rx="11" ry="9" fill="#ffe432" filter={`url(#gem-b2-${uid})`} />
        </g>
      </svg>
    );
  }

  // Claude / Anthropic sunburst sparkle mark
  if (key === "claude") {
    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        aria-hidden="true"
        style={style}
      >
        <g stroke="#ffffff" strokeWidth="2.1" strokeLinecap="round">
          <line x1="12" y1="2.5" x2="12" y2="21.5" />
          <line x1="2.5" y1="12" x2="21.5" y2="12" />
          <line x1="5.2" y1="5.2" x2="18.8" y2="18.8" />
          <line x1="18.8" y1="5.2" x2="5.2" y2="18.8" />
          <line x1="7.3" y1="3.4" x2="16.7" y2="20.6" />
          <line x1="20.6" y1="7.3" x2="3.4" y2="16.7" />
        </g>
        <circle cx="12" cy="12" r="2.6" fill="#ffffff" />
      </svg>
    );
  }

  // Generic crisp geometric mark
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
      style={style}
    >
      <rect x="4" y="4" width="16" height="16" rx="2" stroke="#ffffff" strokeWidth="2.2" />
      <circle cx="12" cy="12" r="3" fill="#ffffff" />
    </svg>
  );
}
