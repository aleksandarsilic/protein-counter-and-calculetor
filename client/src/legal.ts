// Legal documents shown on the Privacy / Terms / Disclaimer / Refund / DPA /
// Imprint pages.
//
// The operator details come from the build environment (see .env.example), so
// a store build always names the real publisher instead of a placeholder. The
// text below is a reasonable starting point, not legal advice: have a
// professional check the wording for your jurisdiction.

const ENV = import.meta.env;

function envText(key: string, fallback = ""): string {
  const value = ENV[key];
  return typeof value === "string" ? value.trim() : fallback;
}

export const OPERATOR = {
  name: envText("VITE_LEGAL_NAME", "Protein Calculator and Counter"),
  shortName: envText("VITE_LEGAL_SHORT_NAME", "Protein"),
  domain: envText("VITE_LEGAL_DOMAIN"),
  contactEmail: envText("VITE_LEGAL_EMAIL"),
  country: envText("VITE_LEGAL_COUNTRY"),
  address: envText("VITE_LEGAL_ADDRESS"),
  vatId: envText("VITE_LEGAL_VAT"),
};

/**
 * How a reader reaches us. Falls back to a sentence that still makes sense
 * when the build has no address configured, instead of printing a blank or a
 * placeholder.
 */
function contact(): string {
  if (OPERATOR.contactEmail) return OPERATOR.contactEmail;
  return "the contact details published with this app";
}

/** The site the app and the API are served from, or a generic description. */
function site(): string {
  if (OPERATOR.domain) return `the website ${OPERATOR.domain}`;
  return "this app";
}

export type LegalPageId =
  | "privacy"
  | "terms"
  | "disclaimer"
  | "refund"
  | "dpa"
  | "imprint";

export interface LegalSection {
  heading?: string;
  text?: string[];
  list?: string[];
}

export interface LegalDocument {
  title: string;
  updated: string;
  intro: string;
  sections: LegalSection[];
}

const UPDATED = "13 September 2026";

function privacySections(): LegalSection[] {
  return [
    {
      heading: "1. Who we are",
      text: [
        `${OPERATOR.name} ("we", "our", "us") operates ${site()} and the related Protein tracking application. If you have questions about this policy, contact us at ${contact()}.`,
      ],
    },
    {
      heading: "2. Information we collect",
      text: [
        "We collect only the information you choose to give us:",
      ],
      list: [
        "Account information — your full name, email address, and an encrypted (hashed) password so you can log in.",
        "Optional profile information — age, weight, and height you enter during setup so we can help you track your goals.",
        "Meal entries — the foods and amounts you log. These are stored locally in your browser and associated with your account.",
        "Device storage — we use your browser's local storage to keep you logged in and remember your theme and preferences.",
        "Server logs — our servers record the IP address, time, and outcome of each request so we can keep the service secure and apply rate limits. These logs are kept for a short period and are not used to build advertising profiles.",
        "Your camera scans (photo and barcode) are processed entirely on your device. Photos are never uploaded to our servers.",
      ],
    },
    {
      heading: "3. How we use your information",
      text: [
        "We use the information above to provide and improve the app: to create and authenticate your account, to send verification emails, to personalise your tracker and daily goal, and to keep the service secure.",
      ],
    },
    {
      heading: "4. Legal basis",
      text: [
        "Under the EU/UK General Data Protection Regulation (GDPR), we process your data on the following bases:",
      ],
      list: [
        "Performance of a contract — providing the account and tracking features you asked for.",
        "Consent — for any non-essential cookies or analytics you opt in to.",
        "Legitimate interests — protecting the service from abuse and improving it.",
        "Legal obligations — keeping records where the law requires it.",
      ],
    },
    {
      heading: "5. Cookies and similar technologies",
      text: [
        "We use browser local storage for 'strictly necessary' purposes only, such as keeping you logged in and remembering your preferences. We do not place analytics or advertising cookies unless you give your consent. If you ever see a cookie banner, non-essential tracking stays off until you accept it, and you can review or withdraw your choice at any time from the footer.",
      ],
    },
    {
heading: "6. Third-party services",
    text: [
      "Recipe and nutrition lookups are made by our own server, not by your device. It calls a few public services on your behalf and caches what it gets, so these services receive the search term or barcode you looked up, not your account data:",
    ],
    list: [
      "TheMealDB - recipe photos, names, and cooking instructions you browse.",
      "Open Food Facts - food search and barcode nutrition lookups.",
      "Our hosting provider, which stores the app's data and serves its pages.",
      "Our email provider, which sends the six-digit sign-in code to the address you gave us.",
    ],
  },
    {
      heading: "7. Data retention",
      text: [
        "We keep your account data while your account is active. You can erase your account and all of its data at any time from inside the app: open the account section on the dashboard and choose \"Delete account\". The deletion is immediate, and it also removes the meals, profile details, and sessions stored on our servers.",
        "Data that is only kept on your device, such as your theme and your locally stored meal history, disappears when you clear your browser storage or uninstall the app.",
      ],
    },
    {
      heading: "8. Your rights",
      text: [
        "Depending on where you live, you may have the right to access, correct, export, or delete your personal data, to object to or restrict processing, and to withdraw consent at any time.",
        `To exercise a right, use the \"Delete account\" control in the app or email ${contact()}, and we will respond within one month.`,
      ],
    },
    {
      heading: "9. Children",
      text: [
        "The app is not directed at children under 13 (or the applicable age in your country), and we do not knowingly collect data from them.",
      ],
    },
    {
      heading: "10. International transfers",
      text: [
        "If we transfer data between countries, we rely on appropriate safeguards such as standard contractual clauses so your data is protected wherever it is processed.",
      ],
    },
    {
      heading: "11. Changes to this policy",
      text: [
        "We may update this policy from time to time. The latest version is always available on this page, and the date above shows when it was last updated.",
      ],
    },
    {
      heading: "12. Contact",
      text: [
        `Questions about this policy or your data? Contact ${OPERATOR.name} at ${contact()}${OPERATOR.address ? `, or by post at ${OPERATOR.address}.` : "."}`,
      ],
    },
  ];
}

function termsSections(): LegalSection[] {
  return [
    {
      heading: "1. Acceptance",
      text: [
        "By creating an account or using the app, you agree to these Terms. If you don't agree, please don't use the service.",
      ],
    },
    {
      heading: "2. The service",
      text: [
        `${OPERATOR.name} is a personal fitness-tracking tool that helps you log meals and work toward a daily protein goal. Results are estimates designed for general wellness.`,
      ],
    },
    {
      heading: "3. Accounts",
      text: [
        "You are responsible for the email address you register and for the password you choose. Keep your login details safe and let us know if you suspect unauthorised use of your account.",
        "You can delete your account and all of its data from inside the app at any time. Deletion is permanent and cannot be undone.",
      ],
    },
    {
      heading: "4. Acceptable use",
      text: [
        "You agree not to misuse the app, including trying to access other accounts, scraping our data, interfering with the service, or using it for any unlawful purpose.",
      ],
    },
    {
      heading: "5. Content and intellectual property",
      text: [
        "The app and its design are ours. Recipe and product data shown comes from third-party databases such as TheMealDB and Open Food Facts, which remain the property of their respective owners and are subject to their licences.",
      ],
    },
    {
      heading: "6. Not medical advice",
      text: [
        "The information in this app is for informational purposes only and is not medical advice. Consult a qualified health professional before making changes to your diet or exercise.",
      ],
    },
    {
      heading: "7. Availability and changes",
      text: [
        "We may improve, change, or pause the service at any time. We will give reasonable notice for changes that affect you.",
      ],
    },
    {
      heading: "8. Termination",
      text: [
        "You can stop using the app at any time. We may suspend or end your account if you break these Terms.",
      ],
    },
    {
      heading: "9. Limitation of liability",
      text: [
        'The app is provided "as is" and "as available". To the maximum extent permitted by law, we are not liable for indirect or consequential losses arising from your use of the app.',
      ],
    },
    {
      heading: "10. Governing law",
      text: OPERATOR.country
        ? [
            `These Terms are governed by the laws of ${OPERATOR.country}. Any disputes are subject to the courts of ${OPERATOR.country}.`,
          ]
        : [
            "These Terms are governed by the laws of the country in which the operator of this app is established. Any disputes are subject to the courts of that country.",
          ],
    },
    {
      heading: "11. Contact",
      text: [`For questions about these Terms, contact ${contact()}.`],
    },
  ];
}

function disclaimerSections(): LegalSection[] {
  return [
    {
      heading: "1. Informational purposes only",
      text: [
        "Everything in this app — including protein values, calorie estimates, recipes, and goals — is provided for general informational and educational purposes only. It is not a substitute for professional medical advice, diagnosis, or treatment.",
      ],
    },
    {
      heading: "2. Not medical advice",
      text: [
        "The app does not create a doctor–patient relationship. Never disregard professional medical advice because of something you read in this app, and never delay seeking it because of something you read here.",
      ],
    },
    {
      heading: "3. Accuracy of estimates",
      text: [
        "Nutrition data comes from third-party sources such as Open Food Facts and TheMealDB, and some values are estimated. Actual serving sizes vary, so numbers may not be exact.",
      ],
    },
    {
      heading: "4. Your responsibility",
      text: [
        "If you have a medical condition, are pregnant, nursing, or on medication, talk to a qualified professional before changing your diet or fitness routine.",
      ],
    },
    {
      heading: "5. No warranties",
      text: [
        'We provide the app "as is" without any warranty of accuracy, completeness, or fitness for a particular purpose.',
      ],
    },
    {
      heading: "6. Limitation of liability",
      text: [
        `To the maximum extent permitted by law, ${OPERATOR.name} is not liable for any loss or harm arising from use of the information in this app.`,
      ],
    },
    {
      heading: "7. Contact",
      text: [`Questions? Contact ${contact()}.`],
    },
  ];
}

function refundSections(): LegalSection[] {
  return [
    {
      heading: "1. Free and paid plans",
      text: [
        `${OPERATOR.shortName} offers a free plan plus optional paid plans (Pro and Team) that unlock extra features. You can see the current plans and prices in Settings at any time.`,
      ],
    },
    {
      heading: "2. How payments are handled",
      text: [
        "Paid plans are sold through the Apple App Store or Google Play, which handle the payment and never share your card details with us. In the current build no payment is collected inside the app; plan selection is stored locally so the features can be tried out.",
      ],
    },
    {
      heading: "3. Refunds",
      text: [
        "Refunds for purchases made through the App Store or Google Play follow that store's own refund policy. You can cancel a paid plan at any time from Settings; cancellation stops future renewals but does not refund the current period unless the store's policy allows it.",
      ],
    },
    {
      heading: "4. Contact",
      text: [
        `Questions about this policy? Contact ${contact()}.`,
      ],
    },
  ];
}

function dpaSections(): LegalSection[] {
  return [
    {
      heading: "1. Roles",
      text: [
        `For the data processed through this app, ${OPERATOR.name} acts as the data controller. Where third parties process data on our instruction, they act as processors.`,
      ],
    },
    {
      heading: "2. What we process",
      text: [
        "We process the personal data described in our Privacy Policy — account information, optional profile details, and meal entries you log.",
      ],
    },
    {
      heading: "3. Sub-processors",
      text: [
        "We may share data with the following categories of processors to operate the service:",
      ],
      list: [
        "Hosting and infrastructure providers — to run and store application data.",
        "Email delivery providers — to send verification and account emails.",
        "Nutrition data providers (TheMealDB, Open Food Facts) — only data you submit when searching, such as search terms or barcodes.",
      ],
    },
    {
      heading: "4. Data subject rights",
      text: [
        "Where users exercise rights such as access, correction, or erasure, we fulfil those requests directly (see the Privacy Policy). A sub-processor may not respond to a data subject request without our authorisation.",
      ],
    },
    {
      heading: "5. Security",
      text: [
        "We apply appropriate technical and organisational measures, including encryption at rest and in transit where applicable, access controls, and routine review of dependencies.",
      ],
    },
    {
      heading: "6. Term",
      text: [
        "This DPA takes effect when you use the service and continues until your data is deleted or the service is discontinued.",
      ],
    },
    {
      heading: "7. Contact",
      text: [`For questions about this agreement, contact ${contact()}.`],
    },
  ];
}

function imprintSections(): LegalSection[] {
  return [
    {
      heading: "1. Service provider",
      text: [OPERATOR.name, OPERATOR.address, OPERATOR.country].filter(
        (line) => line.length > 0,
      ),
    },
    {
      heading: "2. Contact",
      text: [
        OPERATOR.contactEmail ? `Email: ${OPERATOR.contactEmail}` : contact(),
      ],
    },
    {
      heading: "3. Regulatory information",
      text: [
        "The details of the operator of this service are given above. Where the operator is a registered business, its registration number and register are shown here.",
      ],
    },
    {
      heading: "4. VAT number",
      text: [
        OPERATOR.vatId
          ? `VAT registration number: ${OPERATOR.vatId}.`
          : "No VAT number is registered for this service.",
      ],
    },
    {
      heading: "5. Liability for content",
      text: [
        "We prepare the content of this site with care and update it regularly. We accept no liability for the correctness, completeness, or currency of the content.",
      ],
    },
    {
      heading: "6. Liability for links",
      text: [
        "Our pages may contain links to external websites over which we have no control. At the time of linking, no legal violations were apparent. We cannot reasonably monitor these external pages continuously, so if you find an unlawful link, please tell us and we will remove it.",
      ],
    },
    {
      heading: "7. Copyright",
      text: [
        "Text and graphics on this site are subject to copyright. Any use not permitted by law requires our prior written consent.",
      ],
    },
  ];
}

export const LEGAL_PAGES: Record<LegalPageId, LegalDocument> = {
  privacy: {
    title: "Privacy Policy",
    updated: UPDATED,
    intro: `This Privacy Policy explains what ${OPERATOR.name} collects, why we collect it, and how you can control it. By using the app you agree to the collection and use of information as described here.`,
    sections: privacySections(),
  },
  terms: {
    title: "Terms & Conditions",
    updated: UPDATED,
    intro: `These Terms & Conditions ("Terms") govern your use of ${OPERATOR.name}. Please read them carefully before using the app.`,
    sections: termsSections(),
  },
  disclaimer: {
    title: "Medical & Health Disclaimer",
    updated: UPDATED,
    intro: `Please read this disclaimer carefully. It applies to all content and features of ${OPERATOR.name}.`,
    sections: disclaimerSections(),
  },
  refund: {
    title: "Refund & Return Policy",
    updated: UPDATED,
    intro: `This policy explains how and when you can get a refund from ${OPERATOR.name}.`,
    sections: refundSections(),
  },
  dpa: {
    title: "Data Processing Agreement",
    updated: UPDATED,
    intro: `This Data Processing Agreement ("DPA") describes how personal data is handled in connection with ${OPERATOR.name}.`,
    sections: dpaSections(),
  },
  imprint: {
    title: "Imprint (Impressum)",
    updated: UPDATED,
    intro:
      "Information required by law (e.g. by the German Telemediengesetz and similar European rules) to be provided with this website.",
    sections: imprintSections(),
  },
};

export const LEGAL_ORDER: LegalPageId[] = [
  "privacy",
  "terms",
  "disclaimer",
  "refund",
  "dpa",
  "imprint",
];

export const LEGAL_LINKS: Record<LegalPageId, string> = {
  privacy: "Privacy Policy",
  terms: "Terms & Conditions",
  disclaimer: "Medical Disclaimer",
  refund: "Refund Policy",
  dpa: "Data Processing Agreement",
  imprint: "Imprint",
};