import React from "react";

interface Props {
  size?: number;
  className?: string;
}

export const KeyFlowLogo: React.FC<Props> = ({ size = 28, className = "" }) => (
  <img
    src="/keyflow-icon.png"
    width={size}
    height={size}
    alt="KeyFlow"
    draggable={false}
    className={`select-none object-contain ${className}`}
    style={{ width: size, height: size }}
  />
);
