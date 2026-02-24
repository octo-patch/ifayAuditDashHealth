import React from "react";

type IconProps = {
  className?: string;
};

function BaseIcon({ className, children }: React.PropsWithChildren<IconProps>) {
  return (
    <svg
      className={className}
      width="20"
      height="20"
      viewBox="0 0 20 20"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export function GridIcon({ className }: IconProps) {
  return (
    <BaseIcon className={className}>
      <rect x="3" y="3" width="5" height="5" rx="1" stroke="currentColor" strokeWidth="1.5" />
      <rect x="12" y="3" width="5" height="5" rx="1" stroke="currentColor" strokeWidth="1.5" />
      <rect x="3" y="12" width="5" height="5" rx="1" stroke="currentColor" strokeWidth="1.5" />
      <rect x="12" y="12" width="5" height="5" rx="1" stroke="currentColor" strokeWidth="1.5" />
    </BaseIcon>
  );
}

export function BoxCubeIcon({ className }: IconProps) {
  return (
    <BaseIcon className={className}>
      <path d="M10 2.8 16 6v8l-6 3.2L4 14V6L10 2.8Z" stroke="currentColor" strokeWidth="1.5" />
      <path d="M4 6 10 9.2 16 6" stroke="currentColor" strokeWidth="1.5" />
      <path d="M10 9.2V17" stroke="currentColor" strokeWidth="1.5" />
    </BaseIcon>
  );
}

export function ListIcon({ className }: IconProps) {
  return (
    <BaseIcon className={className}>
      <circle cx="4" cy="5" r="1" fill="currentColor" />
      <circle cx="4" cy="10" r="1" fill="currentColor" />
      <circle cx="4" cy="15" r="1" fill="currentColor" />
      <path d="M7 5h9M7 10h9M7 15h9" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
    </BaseIcon>
  );
}

export function TableIcon({ className }: IconProps) {
  return (
    <BaseIcon className={className}>
      <rect x="3" y="4" width="14" height="12" rx="1.5" stroke="currentColor" strokeWidth="1.5" />
      <path d="M3 8h14M8 4v12M12 4v12" stroke="currentColor" strokeWidth="1.5" />
    </BaseIcon>
  );
}

export function TaskIcon({ className }: IconProps) {
  return (
    <BaseIcon className={className}>
      <rect x="3" y="3" width="14" height="14" rx="2" stroke="currentColor" strokeWidth="1.5" />
      <path d="m6.5 10 2 2.2 5-5.2" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />
    </BaseIcon>
  );
}

export function PlugInIcon({ className }: IconProps) {
  return (
    <BaseIcon className={className}>
      <path d="M8 4v4m4-4v4M7 8h6v2a3 3 0 0 1-3 3v3" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
      <path d="M8 16h4" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
    </BaseIcon>
  );
}

export function DocsIcon({ className }: IconProps) {
  return (
    <BaseIcon className={className}>
      <path d="M6 3h6l3 3v10a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1Z" stroke="currentColor" strokeWidth="1.5" />
      <path d="M12 3v3h3M8 10h5M8 13h5" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
    </BaseIcon>
  );
}
