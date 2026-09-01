import { useEffect, useRef, useState } from "react";
import logo from "./imges/logo.png";
import {
  getTodayMeals,
  addTodayMeal,
  totalProtein,
  LoggedMeal,
} from "./meals";
import {
  fetchSuggestions,
  fetchRecipe,
  MealSuggestion,
  Recipe,
} from "./mealApi";
import "./Dashboard.css";

const DAILY_GOAL = 140;
const radius = 52;
const circumference = 2 * Math.PI * radius;

type Unit = "metric" | "imperial";

interface DashboardProps {
  fullName?: string;
  email?: string;
  weightKg?: number | null;
  heightCm?: number | null;
  age?: number | null;
  unit?: Unit;
  onLogout?: () => void;
  userId?: string;
}

function initials(name?: string): string {
  if (!name) return "JD";
  const parts = name.trim().split(/\s+/);
  const first = parts[0]?.[0] ?? "";
  const last = parts[1]?.[0] ?? "";
  return (first + last).toUpperCase() || "JD";
}

const KG_TO_LBS = 2.2046226218;
const CM_TO_IN = 0.3937007874;

function formatWeight(kg: number, unit: Unit): string {
  return unit === "metric"
    ? `${Math.round(kg)} kg`
    : `${Math.round(kg * KG_TO_LBS)} lbs`;
}

function formatHeight(cm: number, unit: Unit): string {
  if (unit === "metric") {
    return `${Math.round(cm)} cm`;
  }
  const totalIn = Math.round(cm * CM_TO_IN);
  const ft = Math.floor(totalIn / 12);
  const inc = totalIn % 12;
  return `${ft}'${inc}"`;
}

function firstName(name?: string): string {
  if (!name) return "there";
  return name.trim().split(/\s+/)[0];
}

// Rough protein estimate per serving (MealDB does not provide nutrition data).
function estimateProtein(recipe: Recipe): number {
  const text = `${recipe.strCategory} ${recipe.strMeal}`.toLowerCase();
  let base = 35;
  if (text.includes("egg")) base = 25;
  else if (text.includes("shrimp") || text.includes("fish") || text.includes("salmon")) base = 30;
  else if (text.includes("beef") || text.includes("steak") || text.includes("lamb")) base = 40;
  else if (text.includes("chicken") || text.includes("turkey")) base = 42;
  else if (text.includes("pork")) base = 36;
  else if (text.includes("lentil") || text.includes("bean") || text.includes("tofu")) base = 22;
  return base;
}

function stepList(instructions: string): string[] {
  return instructions
    .split(/\r?\n|\.\s+/)
    .map((s) => s.trim())
    .filter((s) => s.length > 0)
    .slice(0, 12);
}

function Dashboard({
  fullName,
  email,
  weightKg,
  heightCm,
  age,
  unit = "metric",
  onLogout,
  userId,
}: DashboardProps) {
  const [entered, setEntered] = useState(false);
  const [meals, setMeals] = useState<LoggedMeal[]>([]);
  const [showPicker, setShowPicker] = useState(false);
  const [suggestions, setSuggestions] = useState<MealSuggestion[]>([]);
  const [loadingSug, setLoadingSug] = useState(false);
  const [activeRecipe, setActiveRecipe] = useState<Recipe | null>(null);
  const [addingId, setAddingId] = useState<string | null>(null);

  // Animated counters so the ring fills and numbers count up on load / on add.
  const [displayConsumed, setDisplayConsumed] = useState(0);
  const [displayMeals, setDisplayMeals] = useState(0);
  const consumedRef = useRef(0);
  const mealsCountRef = useRef(0);

  useEffect(() => {
    const t = setTimeout(() => setEntered(true), 60);
    if (userId) {
      setMeals(getTodayMeals(userId));
    }
    return () => clearTimeout(t);
  }, [userId]);

  // Reset the daily counter automatically at midnight so the protein
  // tally always belongs to the current day, even if the page stays open.
  useEffect(() => {
    if (!userId) return;
    const uid = userId;
    let timeout: number;
    function schedule() {
      const now = new Date();
      const next = new Date(now);
      next.setHours(24, 0, 0, 0);
      const ms = next.getTime() - now.getTime();
      timeout = window.setTimeout(() => {
        setMeals(getTodayMeals(uid));
        schedule();
      }, ms);
    }
    schedule();
    return () => clearTimeout(timeout);
  }, [userId]);

  const consumed = totalProtein(meals);

  useEffect(() => {
    const duration = 1200;
    const start = performance.now();
    const fromC = consumedRef.current;
    const toC = consumed;
    const fromM = mealsCountRef.current;
    const toM = meals.length;
    let raf: number;
    function tick(now: number) {
      const t = Math.min(1, (now - start) / duration);
      const eased = 1 - Math.pow(1 - t, 3);
      setDisplayConsumed(Math.round(fromC + (toC - fromC) * eased));
      setDisplayMeals(Math.round(fromM + (toM - fromM) * eased));
      if (t < 1) raf = requestAnimationFrame(tick);
    }
    raf = requestAnimationFrame(tick);
    consumedRef.current = toC;
    mealsCountRef.current = toM;
    return () => cancelAnimationFrame(raf);
  }, [consumed, meals.length]);

  function openPicker() {
    setShowPicker(true);
    setActiveRecipe(null);
    setLoadingSug(true);
    fetchSuggestions()
      .then(setSuggestions)
      .finally(() => setLoadingSug(false));
  }

  async function viewRecipe(id: string) {
    setActiveRecipe(null);
    setAddingId(null);
    const recipe = await fetchRecipe(id);
    setActiveRecipe(recipe);
  }

  function addRecipe(recipe: Recipe) {
    if (!userId) return;
    const protein = estimateProtein(recipe);
    const meal: LoggedMeal = {
      id: recipe.idMeal,
      name: recipe.strMeal,
      protein,
      image: recipe.strMealThumb,
      category: recipe.strCategory,
    };
    const next = addTodayMeal(userId, meal);
    setMeals(next);
    setAddingId(recipe.idMeal);
    setTimeout(() => {
      setShowPicker(false);
      setActiveRecipe(null);
    }, 700);
  }

  const anim = entered ? "entered" : "";
  const percent = Math.min(100, Math.round((displayConsumed / DAILY_GOAL) * 100));
  const offset = circumference - (percent / 100) * circumference;
  const left = Math.max(0, DAILY_GOAL - displayConsumed);

  const bodyStats =
    weightKg && heightCm
      ? `${age ? `${age}y · ` : ""}${formatWeight(weightKg, unit)} · ${formatHeight(heightCm, unit)}`
      : null;

  return (
    <div className="dashboard-page">
      <svg
        className="page-waves"
        viewBox="0 0 1440 320"
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <path
          fill="#E8D5BE"
          fillOpacity="0.5"
          d="M0,288L60,277.3C120,267,240,245,360,240C480,235,600,245,720,256C840,267,960,277,1080,272C1200,267,1320,245,1380,234.7L1440,224L1440,320L1380,320C1320,320,1200,320,1080,320C960,320,840,320,720,320C600,320,480,320,360,320C240,320,120,320,60,320L0,320Z"
        />
        <path
          fill="#C8A17E"
          fillOpacity="0.4"
          d="M0,320L48,312C96,304,192,288,288,277.3C384,267,480,261,576,256C672,251,768,245,864,250.7C960,256,1056,277,1152,288C1248,299,1344,299,1392,296L1440,293.3L1440,320L1392,320C1344,320,1248,320,1152,320C1056,320,960,320,864,320C768,320,672,320,576,320C480,320,384,320,288,320C192,320,96,320,48,320L0,320Z"
        />
      </svg>

      <header className={`dashboard-header ${anim}`}>
        <div className="dashboard-brand">
          <img className="dashboard-logo" src={logo} alt="Protein Calculator and Counter logo" />
          <div className="dashboard-greeting">
            <h2>Welcome in, {firstName(fullName)}</h2>
            <p>
              {email ? `${fullName || "You"} · ${email}` : "Here's your overview for today"}
            </p>
          </div>
        </div>
        <div className="dashboard-avatar-wrap">
          <div className="dashboard-avatar">{initials(fullName)}</div>
          {onLogout && (
            <button className="logout-btn" type="button" onClick={onLogout}>
              Log out
            </button>
          )}
        </div>
      </header>

      <div className={`dashboard-content ${anim}`}>
        {bodyStats && (
          <div className="body-stats-bar">
            <span>{bodyStats}</span>
            <span className="body-stats-note">from your profile</span>
          </div>
        )}

        <div className="anim-item progress-card">
          <div className="progress-ring">
            <svg width="120" height="120">
              <circle
                cx="60"
                cy="60"
                r={radius}
                stroke="#F0E6D8"
                strokeWidth="10"
                fill="none"
              />
              <circle
                cx="60"
                cy="60"
                r={radius}
                stroke="#8B5A3C"
                strokeWidth="10"
                fill="none"
                strokeDasharray={circumference}
                strokeDashoffset={offset}
                strokeLinecap="round"
              />
            </svg>
            <div className="progress-ring-value">
              <strong>{displayConsumed}g</strong>
              <span>of {DAILY_GOAL}g</span>
            </div>
          </div>

          <div className="progress-details">
            <h3>Daily protein goal</h3>
            <p>You have {left}g left to reach your goal</p>
            <div className="macro-row">
              <div className="macro-pill">
                <strong>{displayMeals}</strong>
                <span>Meals</span>
              </div>
              <div className="macro-pill">
                <strong>{displayConsumed}g</strong>
                <span>Logged</span>
              </div>
              <div className="macro-pill">
                <strong>{DAILY_GOAL}g</strong>
                <span>Goal</span>
              </div>
            </div>
          </div>
        </div>

        <div className="anim-item section-title">
          <h3>Today's meals</h3>
          <button className="add-meal-btn" type="button" onClick={openPicker}>
            + Add meal
          </button>
        </div>

        {meals.length === 0 ? (
          <div className="anim-item empty-state first-meal">
            <div className="first-meal-icon" aria-hidden="true">
              <svg viewBox="0 0 24 24" fill="none">
                <path d="M12 3v18M5 8h14M5 16h14" stroke="#8B5A3C" strokeWidth="2" strokeLinecap="round" />
                <circle cx="12" cy="12" r="9" stroke="#8B5A3C" strokeWidth="1.5" />
              </svg>
            </div>
            <h4>No meals logged yet</h4>
            <p>Tap "+ Add meal" above and pick a high-protein meal for today.</p>
          </div>
        ) : (
          <div className="anim-item meal-list">
            {meals.map((m) => (
              <div className="meal-card" key={m.id}>
                {m.image ? (
                  <img className="meal-thumb" src={m.image} alt={m.name} />
                ) : (
                  <div className="meal-thumb meal-thumb-fallback" />
                )}
                <div className="meal-info">
                  <strong>{m.name}</strong>
                  <span>{m.category} · {m.protein}g protein</span>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {showPicker && (
        <div className="meal-modal-backdrop" onClick={() => setShowPicker(false)}>
          <div className="meal-modal" onClick={(e) => e.stopPropagation()}>
            <button
              className="meal-modal-close"
              type="button"
              onClick={() => setShowPicker(false)}
              aria-label="Close"
            >
              ×
            </button>

            {activeRecipe ? (
              <div className="recipe-view">
                <img
                  className="recipe-hero"
                  src={activeRecipe.strMealThumb}
                  alt={activeRecipe.strMeal}
                />
                <h3>{activeRecipe.strMeal}</h3>
                <span className="recipe-category">{activeRecipe.strCategory}</span>

                <div className="recipe-section">
                  <h4>Ingredients</h4>
                  <ul className="recipe-ingredients">
                    {activeRecipe.ingredients.map((ing) => (
                      <li key={ing.name}>
                        <span>{ing.name}</span>
                        <span className="recipe-measure">{ing.measure}</span>
                      </li>
                    ))}
                  </ul>
                </div>

                <div className="recipe-section">
                  <h4>Step-by-step how to prepare</h4>
                  <ol className="recipe-steps">
                    {stepList(activeRecipe.strInstructions).map((step, i) => (
                      <li key={i}>{step}</li>
                    ))}
                  </ol>
                </div>

                <button
                  className="add-recipe-btn"
                  type="button"
                  onClick={() => addRecipe(activeRecipe)}
                >
                  {addingId === activeRecipe.idMeal
                    ? "Added ✓"
                    : `Add to meals (${estimateProtein(activeRecipe)}g protein)`}
                </button>
              </div>
            ) : (
              <>
                <h3>Pick a high-protein meal</h3>
                <p className="meal-modal-sub">
                  Photos and step-by-step preparation come from an online recipe catalog.
                </p>
                {loadingSug ? (
                  <div className="meal-loading">Loading meals…</div>
                ) : (
                  <div className="meal-suggestions">
                    {suggestions.map((s) => (
                      <button
                        className="meal-suggestion"
                        type="button"
                        key={s.idMeal}
                        onClick={() => viewRecipe(s.idMeal)}
                      >
                        <img src={s.strMealThumb} alt={s.strMeal} />
                        <span>{s.strMeal}</span>
                      </button>
                    ))}
                  </div>
                )}
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

export default Dashboard;
