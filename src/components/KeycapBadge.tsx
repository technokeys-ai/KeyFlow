import React from "react";

interface Props {
  keys: string[];
  className?: string;
}

export const KeycapBadge: React.FC<Props> = ({ keys, className = "" }) => (
  <span className={`inline-flex items-center gap-0.5 ${className}`}>
    {keys.map((k, idx) => (
      <kbd key={idx} className="kf-keycap">
        {k}
      </kbd>
    ))}
  </span>
);
