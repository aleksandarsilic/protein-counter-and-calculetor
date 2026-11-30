import { useState } from "react";
import { searchFoods, SearchResult } from "./foodSearchApi";
import { LoggedMeal } from "./meals";
import "./FoodSearch.css";

interface FoodSearchProps {
  onAdd: (meal: LoggedMeal) => void;
}

function FoodSearch({ onAdd }: FoodSearchProps) {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<SearchResult[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [addedId, setAddedId] = useState<string | null>(null);
  const [gramsMap, setGramsMap] = useState<{ [key: string]: string }>({});

  async function doSearch() {
    const q = query.trim();
    if (!q) {
      setError("Type a food name to search.");
      return;
    }
    setLoading(true);
    setError("");
    setResults([]);
    try {
      const items = await searchFoods(q);
      if (items.length === 0) {
        setError(`No results for "${q}". Try a different name.`);
      }
      setResults(items);
    } catch {
      setError("Could not search right now.");
    } finally {
      setLoading(false);
    }
  }

  function handleKeyDown(e: React.KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Enter") doSearch();
  }

  function getGrams(key: string): number {
    return parseFloat(gramsMap[key]) || 100;
  }

  function handleAdd(item: SearchResult, idx: number) {
    const g = getGrams(`${item.barcode || idx}`);
    const factor = g / 100;
    const meal: LoggedMeal = {
      id: `search-${item.barcode || Date.now()}`,
      name: item.name,
      protein: Math.round(item.protein * factor * 10) / 10,
      image: item.image,
      category: item.brand || "Food search",
      calories: Math.round(item.calories * factor),
      carbs: Math.round((item.carbs || 0) * factor * 10) / 10,
      fat: Math.round((item.fat || 0) * factor * 10) / 10,
    };
    onAdd(meal);
    setAddedId(meal.id);
    setTimeout(() => setAddedId(null), 700);
  }

  return (
    <div className="food-search">
      <h3>Search whole foods</h3>
      <p className="food-search-sub">
        Search by name — nutrition from the Open Food Facts database. Set grams for your portion.
      </p>

      <div className="food-search-bar">
        <input
          type="text"
          placeholder="e.g. chicken breast, rice, apple…"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={handleKeyDown}
        />
        <button type="button" onClick={doSearch} disabled={loading}>
          {loading ? "Searching…" : "Search"}
        </button>
      </div>

      {error && <p className="food-search-error">{error}</p>}

      {results.length > 0 && (
        <div className="food-search-list">
          {results.map((item, i) => {
            const key = `${item.barcode || i}`;
            const g = getGrams(key);
            const factor = g / 100;
            const kcal = Math.round(item.calories * factor);
            const pro = Math.round(item.protein * factor * 10) / 10;
            return (
              <div
                className={`food-search-item${addedId === `search-${item.barcode || i}` ? " added" : ""}`}
                key={`${item.barcode}-${i}`}
              >
                {item.image ? (
                  <img className="food-search-thumb" src={item.image} alt={item.name} />
                ) : (
                  <div className="food-search-thumb food-search-thumb-fallback" />
                )}
                <div className="food-search-info">
                  <strong>{item.name}</strong>
                  <span className="food-search-meta">
                    {item.calories} kcal · {item.protein}g / 100g
                    {item.brand ? ` · ${item.brand}` : ""}
                  </span>
                </div>
                <div className="food-search-grams">
                  <input
                    type="number"
                    min="10"
                    step="10"
                    value={gramsMap[key] || "100"}
                    onChange={(e) =>
                      setGramsMap({ ...gramsMap, [key]: e.target.value })
                    }
                  />
                  <span>g</span>
                </div>
                <div className="food-search-total">{kcal} kcal · {pro}g</div>
                <button
                  type="button"
                  className="food-search-add"
                  onClick={() => handleAdd(item, i)}
                  disabled={addedId === `search-${item.barcode || i}`}
                >
                  {addedId === `search-${item.barcode || i}` ? "Added" : "Add"}
                </button>
              </div>
            );
          })}
        </div>
      )}

      {!loading && !error && results.length === 0 && (
        <div className="food-search-empty">
          Type a food name above and tap Search.
        </div>
      )}
    </div>
  );
}

export default FoodSearch;
