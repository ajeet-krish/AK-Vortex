import React, { useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { AnimatePresence, motion } from 'framer-motion';
import { Search, X } from 'lucide-react';
import { NAV_ITEMS } from '../lib/navItems';

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({ open, onClose }) => {
  const [query, setQuery] = useState('');
  const navigate = useNavigate();

  useEffect(() => {
    if (!open) setQuery('');
  }, [open]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && open) onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, onClose]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return NAV_ITEMS;
    return NAV_ITEMS.filter(
      (item) =>
        item.label.toLowerCase().includes(q) ||
        item.keywords.toLowerCase().includes(q) ||
        item.summary.toLowerCase().includes(q)
    );
  }, [query]);

  return (
    <AnimatePresence>
      {open && (
        <div className="fixed inset-0 z-50 flex items-start justify-center pt-20 px-4">
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.14 }}
            onClick={onClose}
            className="fixed inset-0 bg-black/45"
          />
          <motion.div
            initial={{ opacity: 0, y: -8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -8 }}
            transition={{ duration: 0.16, ease: 'easeOut' }}
            role="dialog"
            aria-modal="true"
            aria-label="Search chapters"
            className="relative z-10 w-full max-w-lg rounded-[2px] border border-[var(--rule-hairline)] bg-[var(--bg-plate)]"
          >
            <div className="flex items-center gap-2 border-b border-[var(--rule-hairline)] px-3 py-2.5">
              <Search className="h-4 w-4 text-[var(--ink-muted)]" strokeWidth={1.5} />
              <input
                type="text"
                autoFocus
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search chapters, Mach, Reynolds, STL studies..."
                className="w-full bg-transparent text-sm text-[var(--ink-primary)] placeholder:text-[var(--ink-muted)] focus:outline-none"
              />
              <button
                type="button"
                onClick={onClose}
                aria-label="Close search"
                className="rounded-[2px] p-1 text-[var(--ink-muted)] hover:text-[var(--ink-primary)]"
              >
                <X className="h-3.5 w-3.5" strokeWidth={1.5} />
              </button>
            </div>
            <ul className="max-h-80 overflow-y-auto divide-y divide-[var(--rule-hairline)]">
              {filtered.length === 0 ? (
                <li className="px-4 py-6 text-center font-mono text-xs text-[var(--ink-muted)]">
                  No matching chapters found.
                </li>
              ) : (
                filtered.map((item) => (
                  <li key={item.path}>
                    <button
                      type="button"
                      onClick={() => {
                        navigate(item.path);
                        onClose();
                      }}
                      className="w-full text-left px-4 py-2.5 transition hover:bg-[var(--bg-tint)]"
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-sans-ui text-sm font-medium text-[var(--ink-primary)]">
                          <span className="font-mono text-xs text-[var(--ink-muted)] mr-2">
                            {item.chapter}
                          </span>
                          {item.label}
                        </span>
                        <span className="font-mono text-[10px] text-[var(--ink-muted)]">
                          {item.group}
                        </span>
                      </div>
                      <p className="mt-0.5 text-xs text-[var(--ink-secondary)]">{item.summary}</p>
                    </button>
                  </li>
                ))
              )}
            </ul>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
};
