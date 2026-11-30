import { useEffect, useState } from "react";
import { getRecentFoods, RecentFood } from "./recentFoodsData";
import { getCustomMeals, CustomMeal } from "./customMealsData";
import { foodKey, getAllPrices, setPrice } from "./prices";
import "./Leaderboard.css";

interface LeaderboardProps {
  userId: string;
}

interface Candidate {
  key: string;
  name: string;
  category: string;
  proteinPer100g: number;
  caloriesPer100g: number;
  image?: string;
  source: string;
  price: number | null;
}

type Mode = "per-calorie" | "per-dollar";

const MEDALS = ["gold", "silver", "bronze"] as const;

function Leaderboard({ userId }: LeaderboardProps) {
  const [mode, setMode] = useState<Mode>("per-calorie");
  const [priceInputs, setPriceInputs] = useState<Record<string, string>>({});
  const [candidates, setCandidates] = useState<Candidate[]>([]);

  useEffect(() => {
    if (!userId) return;

    function build() {
      const recents = getRecentFoods(userId).map((f: RecentFood): Candidate => ({
        key: foodKey(f.name, f.category),
        name: f.name,
        category: f.category,
        proteinPer100g: f.protein || 0,
        caloriesPer100g: f.calories || 0,
        image: f.image,
        source: "Recent",
        price: null,
      }));

      const customs = getCustomMeals(userId).map((c: CustomMeal): Candidate => ({
        key: foodKey(c.name, c.category),
        name: c.name,
        category: c.category,
        proteinPer100g: c.proteinPer100g,
        caloriesPer100g: c.caloriesPer100g,
        source: "My Meals",
        price: null,
      }));

      const all = [...recents, ...customs];
      const byKey = new Map<string, Candidate>();
      for (const c of all) {
        const prev = byKey.get(c.key);
        if (!prev || c.source === "My Meals") byKey.set(c.key, c);
      }

      const prices = getAllPrices(userId);
      for (const key of byKey.keys()) {
        const c = byKey.get(key)!;
        c.price = prices[key] ? prices[key].pricePer100g : null;
      }

      setCandidates(Array.from(byKey.values()));
    }

    build();
    return () => {};
  }, [userId]);

  function proteinPerDollar(c: Candidate): number {
    if (!c.price || c.price <= 0) return 0;
    return Math.round((c.proteinPer100g / c.price) * 10) / 10;
  }

  // Grams of protein per 100 kcal.
  function proteinPerCalorie(c: Candidate): number {
    if (c.caloriesPer100g <= 0) return 0;
    return Math.round((c.proteinPer100g / c.caloriesPer100g) * 100 * 10) / 10;
  }

  const perCalorie = candidates
    .filter((c) => c.caloriesPer100g > 0)
    .sort((a, b) => proteinPerCalorie(b) - proteinPerCalorie(a))
    .slice(0, 10);

  const perDollar = candidates
    .filter((c) => c.price && c.price > 0)
    .sort((a, b) => proteinPerDollar(b) - proteinPerDollar(a))
    .slice(0, 10);

  function handlePrice(key: string, value: string) {
    setPriceInputs((prev) => ({ ...prev, [key]: value }));
  }

  function savePrice(key: string, name: string) {
    const val = parseFloat(priceInputs[key] || "");
    if (isNaN(val) || val <= 0) return;
    setPrice(userId, key, name, val);
    setPriceInputs((prev) => {
      const next = { ...prev };
      delete next[key];
      return next;
    });
    // Refresh candidates so the new price shows immediately.
    const refreshed = [...candidates];
    const target = refreshed.find((c) => c.key === key);
    if (target) target.price = val;
    setCandidates(refreshed);
  }

  const show = mode === "per-calorie" ? perCalorie : perDollar;

  return (
    <div className="leaderboard">
      <div className="leaderboard-tabs">
        <button
          type="button"
          className={mode === "per-calorie" ? "leaderboard-tab active" : "leaderboard-tab"}
          onClick={() => setMode("per-calorie")}
        >
          Per calorie
        </button>
        <button
          type="button"
          className={mode === "per-dollar" ? "leaderboard-tab active" : "leaderboard-tab"}
          onClick={() => setMode("per-dollar")}
        >
          Per dollar
        </button>
      </div>

      {mode === "per-calorie" && (
        <p className="leaderboard-sub">
          Most protein for the fewest calories — ranked by grams of protein per 100 kcal. Great for
          leaning out while building muscle.
        </p>
      )}
      {mode === "per-dollar" && (
        <p className="leaderboard-sub">
          Most protein per dollar — add a price (per 100 g) to any food. Budget-friendly eating.
        </p>
      )}

      {show.length === 0 ? (
        <p className="leaderboard-empty">
          {mode === "per-dollar"
            ? "No prices set yet. Type a price (e.g. 2.50 per 100g) next to a food below, then open Per dollar."
            : "Log meals or create custom meals to build your leaderboard."}
        </p>
      ) : (
        <div className="leaderboard-list">
          {show.map((c, i) => {
            const metric =
              mode === "per-calorie"
                ? `${proteinPerCalorie(c)}g / 100 kcal`
                : `${proteinPerDollar(c)}g / $1`;
            const badge = i < 3 ? MEDALS[i] : "";
            return (
              <div className="leaderboard-row" key={c.key}>
                <span className={`leaderboard-rank${badge ? ` ${badge}` : ""}`}>
                  {i + 1}
                </span>
                <div className="leaderboard-info">
                  <strong>{c.name}</strong>
                  <span>{c.category} · {c.source}</span>
                </div>

                {mode === "per-calorie" && c.image ? (
                  <img className="leaderboard-thumb" src={c.image} alt={c.name} />
                ) : null}

                {mode === "per-dollar" && c.price ? (
                  <span className="leaderboard-metric">{metric}</span>
                ) : mode === "per-dollar" ? (
                  <div className="leaderboard-price">
                    <span className="price-prefix">$</span>
                    <input
                      type="number"
                      min="0"
                      step="0.01"
                      placeholder="0.00"
                      value={priceInputs[c.key] || ""}
                      onChange={(e) => handlePrice(c.key, e.target.value)}
                      onBlur={(e) => {
                        if (e.target.value) savePrice(c.key, c.name);
                      }}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") savePrice(c.key, c.name);
                      }}
                    />
                    <span className="price-per">/ 100g</span>
                  </div>
                ) : null}

                {mode === "per-calorie" ? (
                  <span className="leaderboard-metric">{metric}</span>
                ) : null}
              </div>
            );
          })}
        </div>
      )}

      {mode === "per-dollar" && (
        <p className="leaderboard-note">
          Price is stored on this device, per 100 g, and protein value = protein per 100 g ÷ price
          per 100 g.
        </p>
      )}

      {mode === "per-calorie" && (
        <p className="leaderboard-note">
          Score labels: 15+ Excellent · 10+ High · 6+ Good · under 6 Low (grams protein per 100 kcal).
        </p>
      )}
    </div>
  );
}

export default Leaderboard;