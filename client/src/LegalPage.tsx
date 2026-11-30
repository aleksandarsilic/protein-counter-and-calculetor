import { useState } from "react";
import {
  LEGAL_ORDER,
  LEGAL_PAGES,
  LEGAL_LINKS,
  LegalPageId,
  OPERATOR,
} from "./legal";
import "./LegalPage.css";

interface LegalPageProps {
  page: LegalPageId;
  onNavigate: (page: LegalPageId) => void;
  onBack: () => void;
  onOpenCookieSettings: () => void;
}

export default function LegalPage({ page, onNavigate, onBack, onOpenCookieSettings }: LegalPageProps) {
  const doc = LEGAL_PAGES[page];
  const [navOpen, setNavOpen] = useState(false);

  return (
    <div className="legal-page">
      <header className="legal-header">
        <button type="button" className="legal-back" onClick={onBack}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            <path d="M15 18l-6-6 6-6" />
          </svg>
          Back
        </button>
        <span className="legal-brand">{OPERATOR.name}</span>
        <button
          type="button"
          className="legal-nav-toggle"
          onClick={() => setNavOpen((v) => !v)}
          aria-label="Legal documents"
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
            <path d="M3 6h18M3 12h18M3 18h18" />
          </svg>
        </button>
      </header>

      <div className="legal-body">
        <nav className={`legal-nav${navOpen ? " open" : ""}`}>
          <strong className="legal-nav-title">Legal</strong>
          {LEGAL_ORDER.map((id) => (
            <button
              key={id}
              type="button"
              className={id === page ? "legal-nav-link active" : "legal-nav-link"}
              onClick={() => {
                onNavigate(id);
                setNavOpen(false);
              }}
            >
              {LEGAL_LINKS[id]}
            </button>
          ))}
        </nav>

        <article className="legal-doc">
          <h1>{doc.title}</h1>
          <p className="legal-updated">Last updated: {doc.updated}</p>
          <p className="legal-intro">{doc.intro}</p>

          {doc.sections.map((section, i) => (
            <section className="legal-section" key={i}>
              {section.heading && <h2>{section.heading}</h2>}
              {section.text?.map((p, j) => <p key={j}>{p}</p>)}
              {section.list && (
                <ul>
                  {section.list.map((item, j) => (
                    <li key={j}>{item}</li>
                  ))}
                </ul>
              )}
            </section>
          ))}

          <div className="legal-footer-note">
            <button type="button" className="legal-cookie-link" onClick={onOpenCookieSettings}>
              Manage cookie preferences
            </button>
          </div>
        </article>
      </div>
    </div>
  );
}