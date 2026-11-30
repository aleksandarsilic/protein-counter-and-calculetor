import { useEffect, useRef, useState } from "react";
import { Html5Qrcode } from "html5-qrcode";
import { lookupBarcode, BarcodeResult } from "./openFoodFacts";
import { LoggedMeal } from "./meals";
import "./BarcodeScanner.css";

interface BarcodeScannerProps {
  onAdd: (meal: LoggedMeal) => void;
}

function BarcodeScanner({ onAdd }: BarcodeScannerProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const scannerRef = useRef<Html5Qrcode | null>(null);
  const [scanning, setScanning] = useState(false);
  const [result, setResult] = useState<BarcodeResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [calories, setCalories] = useState(0);
  const [protein, setProtein] = useState(0);
  const [grams, setGrams] = useState("100");
  const [addedId, setAddedId] = useState<string | null>(null);
  const [cameraActive, setCameraActive] = useState(false);

  async function startCamera() {
    if (!containerRef.current) return;
    setError("");
    setResult(null);
    setCameraActive(true);
    setScanning(true);

    try {
      const scanner = new Html5Qrcode("barcode-reader");
      scannerRef.current = scanner;

      await scanner.start(
        { facingMode: "environment" },
        {
          fps: 5,
          qrbox: { width: 250, height: 150 },
          aspectRatio: 1.5,
        },
        async (decodedText) => {
          // Stop scanning once a code is found.
          try { await scanner.stop(); } catch { /* ignore */ }
          setScanning(false);
          setCameraActive(false);
          await handleScan(decodedText);
        },
        () => {} // ignore scan errors (no barcode in frame)
      );
    } catch (err) {
      setScanning(false);
      setCameraActive(false);
      setError(
        "Could not access the camera. Check your browser permissions and try again."
      );
    }
  }

  async function stopCamera() {
    if (scannerRef.current) {
      try { await scannerRef.current.stop(); } catch { /* ignore */ }
      try { scannerRef.current.clear(); } catch { /* ignore */ }
      scannerRef.current = null;
    }
    setScanning(false);
    setCameraActive(false);
  }

  // Clean up camera on unmount.
  useEffect(() => {
    return () => { stopCamera(); };
  }, []);

  async function handleScan(barcode: string) {
    setLoading(true);
    setError("");
    setResult(null);
    try {
      const data = await lookupBarcode(barcode);
      if (!data.found) {
        setError(`Barcode ${barcode} not found in the food database.`);
        return;
      }
      setResult(data);
      setCalories(data.calories);
      setProtein(data.protein);
      setGrams("100");
    } catch {
      setError("Could not look up the barcode.");
    } finally {
      setLoading(false);
    }
  }

  function handleManualLookup(e: React.KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Enter") {
      const val = (e.target as HTMLInputElement).value.trim();
      if (val) handleScan(val);
    }
  }

  function addProduct() {
    if (!result) return;
    const g = parseFloat(grams) || 100;
    const factor = g / 100;
    const meal: LoggedMeal = {
      id: `barcode-${result.barcode}-${Date.now()}`,
      name: result.name,
      protein: Math.round(protein * factor * 10) / 10,
      image: result.image,
      category: "Barcode scan",
      calories: Math.round(calories * factor),
      carbs: Math.round((result as any).carbs * factor * 10) / 10,
      fat: Math.round((result as any).fat * factor * 10) / 10,
    };
    onAdd(meal);
    setAddedId(meal.id);
    setTimeout(() => {
      setResult(null);
      setAddedId(null);
    }, 700);
  }

  return (
    <div className="barcode-scanner">
      <div id="barcode-reader" ref={containerRef} className="barcode-reader-box" />

      {!cameraActive && !loading && !result && !addedId && (
        <>
          <button type="button" className="barcode-start-btn" onClick={startCamera}>
            Open camera to scan barcode
          </button>
          <p className="barcode-hint">
            Or enter the barcode number manually:
          </p>
          <input
            type="text"
            inputMode="numeric"
            placeholder="e.g. 5901234123457"
            className="barcode-manual"
            onKeyDown={handleManualLookup}
          />
        </>
      )}

      {scanning && (
        <div className="barcode-status">
          <div className="barcode-spinner" />
          Point your camera at a barcode…
        </div>
      )}

      {loading && (
        <div className="barcode-status">
          <div className="barcode-spinner" />
          Looking up product…
        </div>
      )}

      {error && <p className="barcode-error">{error}</p>}

      {result && !addedId && (
        <div className="barcode-result">
          {result.image && (
            <img className="barcode-img" src={result.image} alt={result.name} />
          )}
          <div className="barcode-result-header">
            <strong>{result.name}</strong>
            {result.brand && <span className="barcode-brand">{result.brand}</span>}
          </div>
          <span className="barcode-serving">
            Per 100g — {result.calories} kcal, {result.protein}g protein
          </span>

          <div className="barcode-fields">
            <label>
              Grams
              <input
                type="number"
                min="10"
                step="10"
                value={grams}
                onChange={(e) => setGrams(e.target.value)}
              />
            </label>
            <label>
              Calories per 100g
              <input
                type="number"
                min="0"
                value={calories}
                onChange={(e) => setCalories(parseInt(e.target.value, 10) || 0)}
              />
            </label>
            <label>
              Protein per 100g (g)
              <input
                type="number"
                min="0"
                step="0.1"
                value={protein}
                onChange={(e) => setProtein(parseFloat(e.target.value) || 0)}
              />
            </label>
          </div>

          <button type="button" className="barcode-add-btn" onClick={addProduct}>
            Add to today ({Math.round(calories * ((parseFloat(grams) || 100) / 100))} kcal, {Math.round(protein * ((parseFloat(grams) || 100) / 100) * 10) / 10}g protein)
          </button>
        </div>
      )}

      {addedId && <p className="barcode-success">Added!</p>}

      {cameraActive && !scanning && !loading && !result && (
        <button type="button" className="barcode-stop-btn" onClick={stopCamera}>
          Cancel
        </button>
      )}
    </div>
  );
}

export default BarcodeScanner;
