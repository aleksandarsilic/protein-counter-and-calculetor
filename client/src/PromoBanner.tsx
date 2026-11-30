import "./PromoBanner.css";

interface PromoBannerProps {
  onScanBarcode: () => void;
}

// A tip that helps the user log a meal, not an advertisement: the app is free
// and must not imply a paid tier it does not have.
export default function PromoBanner({ onScanBarcode }: PromoBannerProps) {
  return (
    <div className="anim-item promo-banner">
      <div className="promo-badge">TIP</div>
      <div className="promo-copy">
        <strong>Logging a meal takes seconds</strong>
        <span>Scan a barcode and the protein per 100 g is added to today's goal for you.</span>
      </div>
      <button className="promo-btn" type="button" onClick={onScanBarcode}>
        Scan a barcode
      </button>
    </div>
  );
}
