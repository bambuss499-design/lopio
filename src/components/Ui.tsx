import type { ReactNode } from "react";

export function Toggle({
  on,
  onChange,
  label,
}: {
  on: boolean;
  onChange: (v: boolean) => void;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      className={`toggle ${on ? "on" : ""}`}
      onClick={() => onChange(!on)}
    />
  );
}

export function Modal({
  title,
  children,
  actions,
  onClose,
}: {
  title: string;
  children: ReactNode;
  actions: ReactNode;
  onClose?: () => void;
}) {
  return (
    <div
      className="modal-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose?.();
      }}
    >
      <div className="modal" role="dialog" aria-label={title}>
        <h3>{title}</h3>
        <div>{children}</div>
        <div className="modal-actions">{actions}</div>
      </div>
    </div>
  );
}

export function Toasts({
  error,
  notice,
  onDismiss,
}: {
  error: string | null;
  notice: string | null;
  onDismiss: () => void;
}) {
  return (
    <div className="toast-stack">
      {error && (
        <div className="toast error" onClick={onDismiss}>
          {error}
        </div>
      )}
      {notice && (
        <div className="toast notice" onClick={onDismiss}>
          {notice}
        </div>
      )}
    </div>
  );
}
