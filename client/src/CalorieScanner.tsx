import { useRef, useState } from "react";
import { recognizeFood } from "./foodRecognition";
import { estimateFromLabel, DEFAULT_ESTIMATE, FoodEntry } from "./foodCalories";
import { LoggedMeal } from "./meals";
import "./CalorieScanner.css";

interface CalorieScannerProps {
  onAdd: (meal: LoggedMeal) => void;
}

function CalorieScanner({ onAdd }: CalorieScannerProps) {
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const imgRef = useRef<HTMLImageElement | null>(null);
  const [preview, setPreview] = useState<string | null>(null);
  const [analyzing, setAnalyzing] = useState(false);
  const [result, setResult] = useState<FoodEntry | null>(null);
  const [confidence, setConfidence] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [calories, setCalories] = useState<number>(DEFAULT_ESTIMATE.calories);
  const [protein, setProtein] = useState<number>(DEFAULT_ESTIMATE.protein);
  const [addedId, setAddedId] = useState<string | null>(null);

  function handleFile(file: File | undefined) {
    if (!file) return;
    setError("");
    setResult(null);
    setConfidence(null);
    setAddedId(null);
    const url = URL.createObjectURL(file);
    setPreview(url);
  }

  async function handleAnalyze() {
    setError("");
    if (!imgRef.current || !preview) {
      setError("Take or choose a photo first.");
      return;
    }
    setAnalyzing(true);
    try {
      // Ensure the image is fully loaded before classifying.
      if (!imgRef.current.complete) {
        await new Promise<void>((resolve) => {
          imgRef.current!.onload = () => resolve();
        });
      }
      const rec = await recognizeFood(imgRef.current);
      const entry = rec ? estimateFromLabel(rec.label) : null;
      const finalEntry = entry ?? DEFAULT_ESTIMATE;
      setResult(finalEntry);
      setConfidence(rec ? Math.round(rec.probability * 100) : null);
      setCalories(finalEntry.calories);
      setProtein(finalEntry.protein);
    } catch {
      setError("Could not analyze the photo.");
    } finally {
      setAnalyzing(false);
    }
  }

  function handleAdd() {
    if (!result) return;
    const kcal = Number(calories) > 0 ? Math.round(Number(calories)) : 0;
    const prot = Number(protein) > 0 ? Math.round(Number(protein) * 10) / 10 : 0;
    const meal: LoggedMeal = {
      id: `photo-${Date.now()}`,
      name: result.name,
      protein: prot,
      image: "",
      category: "Photo scan",
      calories: kcal,
    };
    onAdd(meal);
    setAddedId(meal.id);
    setTimeout(() => {
      setPreview(null);
      setResult(null);
      setConfidence(null);
    }, 700);
  }

  return (
    <div className="scanner">
      <input
        ref={fileInputRef}
        type="file"
        accept="image/*"
        capture="environment"
        hidden
        onChange={(e) => handleFile(e.target.files?.[0])}
      />

      <button
        type="button"
        className="scanner-capture"
        onClick={() => fileInputRef.current?.click()}
      >
        Take a photo of your food
      </button>
      <p className="scanner-hint">
        On a phone this opens your camera; on a computer, pick an image file.
      </p>

      {preview && (
        <div className="scanner-preview">
          <img
            ref={imgRef}
            src={preview}
            alt="Food preview"
            crossOrigin="anonymous"
          />
          <button
            type="button"
            className="scanner-analyze"
            onClick={handleAnalyze}
            disabled={analyzing}
          >
            {analyzing ? "Counting calories…" : "Count calories"}
          </button>
        </div>
      )}

      {error && <p className="scanner-error">{error}</p>}

      {result && !addedId && (
        <div className="scanner-result">
          <div className="scanner-result-head">
            <strong>{result.name}</strong>
            {confidence !== null && (
              <span className="scanner-confidence">{confidence}% match</span>
            )}
          </div>
          <div className="scanner-fields">
            <label className="scanner-cal-label">
              Calories
              <input
                type="number"
                min="0"
                value={calories}
                onChange={(e) => setCalories(parseInt(e.target.value, 10) || 0)}
              />
            </label>
            <label className="scanner-cal-label">
              Protein (g)
              <input
                type="number"
                min="0"
                step="0.1"
                value={protein}
                onChange={(e) => setProtein(parseFloat(e.target.value) || 0)}
              />
            </label>
          </div>
          <p className="scanner-estimate-note">
            Estimates are rough — adjust to match the portion you actually ate.
          </p>
          <button type="button" className="scanner-add" onClick={handleAdd}>
            Add to today ({Math.round(Number(protein) * 10) / 10}g protein · {Math.round(Number(calories))} kcal)
          </button>
        </div>
      )}

      {addedId && <p className="scanner-success">Added!</p>}
    </div>
  );
}

export default CalorieScanner;
