import React from 'react';
import { MathFormula } from './MathFormula';

export const MonographChapter: React.FC<{
  chapterLabel: string;
  title: string;
  lead: string;
  children: React.ReactNode;
}> = ({ chapterLabel, title, lead, children }) => (
  <article className="space-y-8">
    <header className="border-b border-[var(--rule-strong)] pb-6">
      <div className="font-mono text-xs uppercase tracking-widest text-[var(--accent-blueprint)] mb-2">
        {chapterLabel}
      </div>
      <h1 className="font-serif-body text-3xl sm:text-4xl font-semibold tracking-tight text-[var(--ink-primary)] leading-tight">
        {title}
      </h1>
      <p className="mt-4 font-serif-body text-base sm:text-lg leading-relaxed text-[var(--ink-secondary)] max-w-[74ch]">
        {lead}
      </p>
    </header>
    <div className="space-y-8">{children}</div>
  </article>
);

export const StudyMetadataStrip: React.FC<{
  cadFile: string;
  caseFile: string;
  meshSummary: string;
  solverSummary: string;
}> = ({ cadFile, caseFile, meshSummary, solverSummary }) => (
  <div className="grid grid-cols-2 lg:grid-cols-4 gap-3 rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] p-3.5">
    <div>
      <div className="font-mono text-[10px] uppercase tracking-wider text-[var(--ink-muted)]">CAD Geometry</div>
      <div className="mt-0.5 font-mono text-xs font-medium text-[var(--ink-primary)] truncate">{cadFile}</div>
    </div>
    <div>
      <div className="font-mono text-[10px] uppercase tracking-wider text-[var(--ink-muted)]">Case Config</div>
      <div className="mt-0.5 font-mono text-xs font-medium text-[var(--ink-primary)] truncate">{caseFile}</div>
    </div>
    <div>
      <div className="font-mono text-[10px] uppercase tracking-wider text-[var(--ink-muted)]">Domain Grid</div>
      <div className="mt-0.5 font-mono text-xs font-medium text-[var(--ink-primary)] tabular-nums">{meshSummary}</div>
    </div>
    <div>
      <div className="font-mono text-[10px] uppercase tracking-wider text-[var(--ink-muted)]">Solver Kernel</div>
      <div className="mt-0.5 font-mono text-xs font-medium text-[var(--ink-primary)]">{solverSummary}</div>
    </div>
  </div>
);

export const ReportSection: React.FC<{
  number: string;
  title: string;
  children: React.ReactNode;
}> = ({ number, title, children }) => (
  <section className="space-y-4">
    <h2 className="font-serif-body text-xl sm:text-2xl font-semibold text-[var(--ink-primary)] flex items-baseline gap-2.5">
      <span className="font-mono text-xs text-[var(--ink-muted)]">{number}</span>
      <span>{title}</span>
    </h2>
    <div className="prose-monograph max-w-[74ch] space-y-4">{children}</div>
  </section>
);

export const MarginNote: React.FC<{
  label: string;
  children: React.ReactNode;
}> = ({ label, children }) => (
  <aside className="my-3 rounded-[2px] border-l-2 border-[var(--accent-blueprint)] bg-[var(--bg-tint)] px-3.5 py-2.5 text-xs text-[var(--ink-secondary)]">
    <span className="font-mono text-[10px] uppercase tracking-wider text-[var(--accent-blueprint)] font-semibold mr-2">
      {label}:
    </span>
    <span className="font-mono text-[11px]">{children}</span>
  </aside>
);

export const WideBand: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <div className="my-6">{children}</div>
);

export const MathBlock: React.FC<{
  tex: string;
  eqNumber: string;
  caption?: string;
}> = ({ tex, eqNumber, caption }) => (
  <div className="my-5 rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] px-4 py-3">
    <div className="flex items-center justify-between gap-4">
      <div className="flex-1 overflow-x-auto">
        <MathFormula display tex={tex} />
      </div>
      <span className="font-mono text-xs text-[var(--ink-muted)] shrink-0">({eqNumber})</span>
    </div>
    {caption && (
      <div className="mt-2 pt-2 border-t border-[var(--rule-hairline)] text-xs text-[var(--ink-muted)]">
        {caption}
      </div>
    )}
  </div>
);

export interface TableColumn {
  key: string;
  header: string;
  align?: 'left' | 'right';
  mono?: boolean;
}

export const BooktabsTable: React.FC<{
  tableNumber: string;
  caption: string;
  columns: TableColumn[];
  rows: Record<string, string | number>[];
}> = ({ tableNumber, caption, columns, rows }) => (
  <div className="my-6 booktabs-wrap">
    <div className="mb-2 text-xs text-[var(--ink-secondary)]">
      <span className="font-mono font-semibold text-[var(--ink-primary)] mr-2">{tableNumber}</span>
      {caption}
    </div>
    <div className="overflow-x-auto border-y-2 border-[var(--rule-strong)] bg-[var(--bg-plate)]">
      <table className="w-full text-sm border-collapse">
        <thead>
          <tr className="border-b border-[var(--rule-strong)] bg-[var(--bg-tint)]">
            {columns.map((col) => (
              <th
                key={col.key}
                className={`py-2.5 px-3.5 font-mono text-[11px] uppercase tracking-wider text-[var(--ink-muted)] ${
                  col.align === 'right' ? 'text-right' : 'text-left'
                }`}
              >
                {col.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="divide-y divide-[var(--rule-hairline)]">
          {rows.map((row, idx) => (
            <tr key={idx}>
              {columns.map((col) => (
                <td
                  key={col.key}
                  className={`py-2.5 px-3.5 ${col.align === 'right' ? 'text-right' : 'text-left'} ${
                    col.mono ? 'font-mono text-xs tabular-nums' : 'text-[var(--ink-primary)]'
                  }`}
                >
                  {row[col.key]}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  </div>
);

export const StaticFigure: React.FC<{
  src: string;
  alt: string;
  figureNumber: string;
  caption: string;
}> = ({ src, alt, figureNumber, caption }) => (
  <figure className="my-6 rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)] p-3 sm:p-4">
    <img src={src} alt={alt} loading="lazy" className="w-full h-auto rounded-[2px] block" />
    <figcaption className="mt-3 pt-2.5 border-t border-[var(--rule-hairline)] text-xs text-[var(--ink-secondary)] leading-relaxed">
      <span className="font-mono font-semibold text-[var(--ink-primary)] mr-2">{figureNumber}</span>
      {caption}
    </figcaption>
  </figure>
);
