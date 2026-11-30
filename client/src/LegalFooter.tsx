import { LEGAL_ORDER, LEGAL_LINKS, LegalPageId, OPERATOR } from "./legal";
import "./LegalFooter.css";

interface LegalFooterProps {
  onOpenLegal: (page: LegalPageId) => void;
  onOpenCookieSettings: () => void;
}

// Site footer with copyright and the legal pages linked from every screen.
export default function LegalFooter({ onOpenLegal, onOpenCookieSettings }: LegalFooterProps) {
  const year = new Date().getFullYear();

  return (
    <footer className="legal-footer">
      <div className="legal-footer-inner">
        <p className="legal-footer-copyright">
          © {year} {OPERATOR.name}. All rights reserved.
        </p>
        <nav className="legal-footer-links">
          {LEGAL_ORDER.map((id) => (
            <button
              key={id}
              type="button"
              className="legal-footer-link"
              onClick={() => onOpenLegal(id)}
            >
              {LEGAL_LINKS[id]}
            </button>
          ))}
          <button
            type="button"
            className="legal-footer-link"
            onClick={onOpenCookieSettings}
          >
            Cookie settings
          </button>
        </nav>
      </div>
    </footer>
  );
}