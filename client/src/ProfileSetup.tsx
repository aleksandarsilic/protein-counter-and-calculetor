import { useState } from "react";
import BackgroundWaves from "./Background";
import "./ProfileSetup.css";

const API_URL = import.meta.env.VITE_API_URL as string;
const KG_TO_LBS = 2.2046226218;
const CM_TO_IN = 0.3937007874;

type Unit = "metric" | "imperial";

interface ProfileSetupProps {
  email: string;
  fullName: string;
  onSaved: (age: number, weightKg: number, heightCm: number, unit: Unit) => void;
}

function ProfileSetup({ email, fullName, onSaved }: ProfileSetupProps) {
  const [unit, setUnit] = useState<Unit>("metric");
  const [age, setAge] = useState<string>("");

  // Canonical values in the metric system (kg and cm). The UI shows them in the selected unit.
  const [weightKg, setWeightKg] = useState<number | null>(null);
  const [heightCm, setHeightCm] = useState<number | null>(null);

  // Temporary fields for imperial display
  const [feet, setFeet] = useState<string>("");
  const [inches, setInches] = useState<string>("");

  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  function switchUnit(next: Unit) {
    if (next === unit) return;
    // Pri prelasku na imperijalni, popunimo feet/inch iz cm.
    if (next === "imperial" && heightCm) {
      const totalIn = heightCm * CM_TO_IN;
      const ft = Math.floor(totalIn / 12);
      const inc = Math.round(totalIn % 12);
      setFeet(String(ft));
      setInches(String(inc));
    }
    setUnit(next);
  }

  function weightInputValue(): string {
    if (weightKg === null) return "";
    return unit === "metric"
      ? String(weightKg)
      : (weightKg * KG_TO_LBS).toFixed(1);
  }

  function handleWeightChange(value: string) {
    const num = parseFloat(value);
    if (value === "" || Number.isNaN(num)) {
      setWeightKg(null);
      return;
    }
    // Convert back to kg
    setWeightKg(unit === "metric" ? num : num / KG_TO_LBS);
  }

  function handleHeightChange(value: string) {
    const num = parseFloat(value);
    if (value === "" || Number.isNaN(num)) {
      setHeightCm(null);
      return;
    }
    setHeightCm(unit === "metric" ? num : num / CM_TO_IN);
  }

  function handleImperialHeightChange() {
    const ft = parseFloat(feet) || 0;
    const inc = parseFloat(inches) || 0;
    setHeightCm((ft * 12 + inc) / CM_TO_IN);
  }

  async function handleSave() {
    setError("");

    const ageNum = parseInt(age, 10);
    if (age === "" || Number.isNaN(ageNum) || ageNum < 1 || ageNum > 120) {
      setError("Please enter a valid age.");
      return;
    }
    if (weightKg === null || weightKg <= 0) {
      setError("Please enter your weight.");
      return;
    }
    if (heightCm === null || heightCm <= 0) {
      setError("Please enter your height.");
      return;
    }

    setLoading(true);
    try {
      const res = await fetch(`${API_URL}/auth/profile`, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          email,
          age: ageNum,
          weightKg: Math.round(weightKg * 10) / 10,
          heightCm: Math.round(heightCm),
        }),
      });

      const data = await res.json();
      if (!res.ok) {
        setError(data.message || "Something went wrong.");
        return;
      }

      onSaved(
        data.user.age !== null ? data.user.age : ageNum,
        data.user.weightKg !== null ? data.user.weightKg : weightKg,
        data.user.heightCm !== null ? data.user.heightCm : heightCm,
        unit
      );
    } catch {
      setError("Could not reach the server.");
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="profile-page">
      <BackgroundWaves />
      <div className="profile-card">
        <div className="profile-mark" aria-hidden="true" />
        <h1>Tell us about yourself</h1>
        <p className="profile-subtitle">
          Hi {fullName || "there"}! Your age, weight and height help calculate a
          protein goal that fits you.
        </p>

        <div className="unit-toggle">
          <button
            type="button"
            className={unit === "metric" ? "unit-btn active" : "unit-btn"}
            onClick={() => switchUnit("metric")}
          >
            Metric (kg / cm)
          </button>
          <button
            type="button"
            className={unit === "imperial" ? "unit-btn active" : "unit-btn"}
            onClick={() => switchUnit("imperial")}
          >
            Imperial (lbs / ft·in)
          </button>
        </div>

        <div className="field">
          <label>Age</label>
          <div className="input-with-unit">
            <input
              type="number"
              inputMode="numeric"
              placeholder="e.g. 25"
              value={age}
              onChange={(e) => setAge(e.target.value)}
            />
            <span className="unit-suffix">years</span>
          </div>
        </div>

        <div className="field">
          <label>Weight</label>
          {unit === "metric" ? (
            <div className="input-with-unit">
              <input
                type="number"
                inputMode="decimal"
                placeholder="e.g. 70"
                value={weightInputValue()}
                onChange={(e) => handleWeightChange(e.target.value)}
              />
              <span className="unit-suffix">kg</span>
            </div>
          ) : (
            <div className="input-with-unit">
              <input
                type="number"
                inputMode="decimal"
                placeholder="e.g. 154"
                value={weightInputValue()}
                onChange={(e) => handleWeightChange(e.target.value)}
              />
              <span className="unit-suffix">lbs</span>
            </div>
          )}
        </div>

        <div className="field">
          <label>Height</label>
          {unit === "metric" ? (
            <div className="input-with-unit">
              <input
                type="number"
                inputMode="decimal"
                placeholder="e.g. 175"
                value={heightCm === null ? "" : String(Math.round(heightCm))}
                onChange={(e) => handleHeightChange(e.target.value)}
              />
              <span className="unit-suffix">cm</span>
            </div>
          ) : (
            <div className="imperial-height">
              <div className="input-with-unit">
                <input
                  type="number"
                  inputMode="numeric"
                  placeholder="5"
                  value={feet}
                  onChange={(e) => {
                    setFeet(e.target.value);
                    handleImperialHeightChange();
                  }}
                />
                <span className="unit-suffix">ft</span>
              </div>
              <div className="input-with-unit">
                <input
                  type="number"
                  inputMode="numeric"
                  placeholder="10"
                  value={inches}
                  onChange={(e) => {
                    setInches(e.target.value);
                    handleImperialHeightChange();
                  }}
                />
                <span className="unit-suffix">in</span>
              </div>
            </div>
          )}
        </div>

        {error && <p className="form-message form-error">{error}</p>}

        <button
          type="button"
          className="submit-btn"
          onClick={handleSave}
          disabled={loading}
        >
          {loading ? "Saving..." : "Save & continue"}
        </button>
      </div>
    </div>
  );
}

export default ProfileSetup;
