import React from 'react';

interface FigurePlateProps {
  src: string;
  alt: string;
  figureNumber: string;
  caption: string;
}

export const FigurePlate: React.FC<FigurePlateProps> = ({
  src,
  alt,
  figureNumber,
  caption,
}) => {
  return (
    <figure className="my-6 rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] p-3 sm:p-4">
      <img src={src} alt={alt} loading="lazy" className="w-full h-auto rounded-[2px] block" />
      <figcaption className="mt-3 pt-2.5 border-t border-[var(--rule-hairline)] text-xs text-[var(--ink-secondary)] leading-relaxed">
        <span className="font-mono font-semibold text-[var(--ink-primary)] mr-2">
          {figureNumber}
        </span>
        {caption}
      </figcaption>
    </figure>
  );
};
