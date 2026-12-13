export function Logo({ size = 22 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 100 100"
      aria-label="Lopio"
      role="img"
    >
      <rect width="100" height="100" rx="22" fill="#0A1128" />
      <path
        d="M54.5 75.6A26 26 0 1 1 75.6 54.5"
        fill="none"
        stroke="#3B82F6"
        strokeWidth="9"
        strokeLinecap="round"
      />
      <circle cx="68.4" cy="68.4" r="6" fill="#93C5FD" />
    </svg>
  );
}
