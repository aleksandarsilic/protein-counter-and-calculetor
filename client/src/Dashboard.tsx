import { useEffect, useRef, useState } from "react";
import logo from "./imges/logo.png";
import {
  getTodayMeals,
  addTodayMeal,
  removeTodayMeal,
  totalProtein,
  totalCalories,
  totalCarbs,
  totalFat,
  totalFiber,
  groupMealsByType,
  LoggedMeal,
  MealType,
} from "./meals";
import CalorieScanner from "./CalorieScanner";
import BarcodeScanner from "./BarcodeScanner";
import FoodSearch from "./FoodSearch";
import RecentFoods from "./RecentFoods";
import CustomMeals from "./CustomMeals";
import StatsPanel from "./StatsPanel";
import Leaderboard from "./Leaderboard";
import PromoBanner from "./PromoBanner";
import { currentStreak } from "./analytics";
import {
  trackRecentFood,
  getRecentFoods,
  RecentFood,
} from "./recentFoodsData";
import { usePwaInstall } from "./usePwaInstall";
import LegalFooter from "./LegalFooter";
import { LegalPageId } from "./legal";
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
const REMINDER_HOUR = 19; // 7 PM
const BEHIND_FRACTION = 0.7; // less than 70% of the goal by evening

type Unit = "metric" | "imperial";
type Theme = "light" | "dark";

interface DashboardProps {
  fullName?: string;
  email?: string;
  weightKg?: number | null;
  heightCm?: number | null;
  age?: number | null;
  unit?: Unit;
  onLogout?: () => void;
  onOpenSettings?: () => void;
  userId?: string;
  theme?: Theme;
  onToggleTheme?: () => void;
  onOpenLegal?: (page: LegalPageId) => void;
  onOpenCookieSettings?: () => void;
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
  onOpenSettings,
  userId,
  theme = "light",
  onToggleTheme,
  onOpenLegal,
  onOpenCookieSettings,
}: DashboardProps) {
  const [entered, setEntered] = useState(false);
  const [meals, setMeals] = useState<LoggedMeal[]>([]);
  const [showPicker, setShowPicker] = useState(false);
  const [showStats, setShowStats] = useState(false);
  const [showValue, setShowValue] = useState(false);
  const [streak, setStreak] = useState(0);
  const [mainTab, setMainTab] = useState<"recent" | "custom" | "meals" | "search" | "scan" | "barcode">("recent");
  const [suggestions, setSuggestions] = useState<MealSuggestion[]>([]);
  const [loadingSug, setLoadingSug] = useState(false);
  const [activeRecipe, setActiveRecipe] = useState<Recipe | null>(null);
  const [addingId, setAddingId] = useState<string | null>(null);
  const [quickRecents, setQuickRecents] = useState<RecentFood[]>([]);
  const [undoMeal, setUndoMeal] = useState<LoggedMeal | null>(null);
  const [reminderVisible, setReminderVisible] = useState(false);
  const { canInstall, install } = usePwaInstall();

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
    if (userId) setStreak(currentStreak(userId, DAILY_GOAL));
  }, [userId, meals]);

  // Keep the quick-add chips in sync with the most recent foods.
  useEffect(() => {
    if (!userId) return;
    setQuickRecents(getRecentFoods(userId).slice(0, 3));
  }, [userId, meals]);

  // Auto-hide the undo toast after a few seconds.
  useEffect(() => {
    if (!undoMeal) return;
    const t = setTimeout(() => setUndoMeal(null), 5000);
    return () => clearTimeout(t);
  }, [undoMeal]);

  // Evening reminder: when it's late enough and we're behind pace, nudge.
  useEffect(() => {
    if (!userId) return;
    const d = new Date();
    const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(
      d.getDate()
    ).padStart(2, "0")}`;
    const dismissed = localStorage.getItem(`protein.reminder.dismissed.${key}`) === "1";
    const behind = consumed < DAILY_GOAL * BEHIND_FRACTION;
    const evening = d.getHours() >= REMINDER_HOUR;
    if (evening && behind && !dismissed && !reminderVisible) {
      setReminderVisible(true);
    }
  }, [meals, consumed, reminderVisible, userId]);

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
    setMainTab("meals");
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
    trackRecentFood(userId, meal, "recipe");
    setAddingId(recipe.idMeal);
    setTimeout(() => {
      setShowPicker(false);
      setActiveRecipe(null);
    }, 700);
  }

  function addScannedMeal(meal: LoggedMeal) {
    if (!userId) return;
    const next = addTodayMeal(userId, meal);
    setMeals(next);
    const source = meal.category === "Photo scan" ? "scan" : meal.category === "Barcode scan" ? "barcode" : "search";
    trackRecentFood(userId, meal, source);
  }

  // One-tap quick add straight from the dashboard chips.
  function quickAdd(food: RecentFood) {
    if (!userId) return;
    const meal: LoggedMeal = {
      id: `${food.id}-quick-${Date.now()}`,
      name: food.name,
      protein: food.protein,
      image: food.image,
      category: food.category,
      calories: food.calories,
    };
    const next = addTodayMeal(userId, meal);
    setMeals(next);
    trackRecentFood(userId, meal, food.source);
    setUndoMeal(meal);
  }

  function undoLastAdd() {
    if (!userId || !undoMeal) return;
    const next = removeTodayMeal(userId, undoMeal.id);
    setMeals(next);
    setUndoMeal(null);
  }

  function dismissReminder() {
    const d = new Date();
    const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(
      d.getDate()
    ).padStart(2, "0")}`;
    localStorage.setItem(`protein.reminder.dismissed.${key}`, "1");
    setReminderVisible(false);
  }

  async function enableReminderNotifications() {
    if (!("Notification" in window)) return;
    const permission = await Notification.requestPermission();
    if (permission === "granted") {
      const n = new Notification("Reminders on", {
        body: "We'll nudge you in the evening if you're behind your protein goal.",
        icon: "/icons/icon-192.png",
        tag: "protein-reminders-on",
      });
      n.close();
      setTimeout(() => n.close(), 3000);
    }
  }

  const anim = entered ? "entered" : "";
  const calories = totalCalories(meals);
  const carbs = totalCarbs(meals);
  const fat = totalFat(meals);
  const fiber = totalFiber(meals);
  const percent = Math.min(100, Math.round((displayConsumed / DAILY_GOAL) * 100));
  const offset = circumference - (percent / 100) * circumference;
  const left = Math.max(0, DAILY_GOAL - displayConsumed);
  const groupedMeals = groupMealsByType(meals);
  const mealTypeLabels: Record<MealType, string> = {
    breakfast: "Breakfast",
    lunch: "Lunch",
    dinner: "Dinner",
    snack: "Snack",
    other: "Other",
  };
  const mealTypeOrder: MealType[] = ["breakfast", "lunch", "dinner", "snack", "other"];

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
          fill="var(--wave-1)"
          fillOpacity="0.5"
          d="M0,288L60,277.3C120,267,240,245,360,240C480,235,600,245,720,256C840,267,960,277,1080,272C1200,267,1320,245,1380,234.7L1440,224L1440,320L1380,320C1320,320,1200,320,1080,320C960,320,840,320,720,320C600,320,480,320,360,320C240,320,120,320,60,320L0,320Z"
        />
        <path
          fill="var(--wave-2)"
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
                  {streak > 0
                    ? `${streak}-day streak · stay consistent`
                    : email
                    ? `${fullName || "You"} · ${email}`
                    : "Here's your overview for today"}
                </p>
          </div>
        </div>
        <div className="dashboard-avatar-wrap">
          <button
            className="theme-btn"
            type="button"
            onClick={onToggleTheme}
            aria-label={theme === "dark" ? "Switch to light mode" : "Switch to dark mode"}
            title={theme === "dark" ? "Switch to light mode" : "Switch to dark mode"}
          >
            {theme === "dark" ? (
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
                <circle cx="12" cy="12" r="4" />
                <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
              </svg>
            ) : (
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z" />
              </svg>
            )}
          </button>
          {canInstall && (
            <button className="install-btn" type="button" onClick={() => install()}>
              Install app
            </button>
          )}
          {onOpenSettings && (
            <button
              className="theme-btn"
              type="button"
              onClick={onOpenSettings}
              aria-label="Settings"
              title="Settings"
            >
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <circle cx="12" cy="12" r="3" />
                <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
              </svg>
            </button>
          )}
          <div className="dashboard-avatar">{initials(fullName)}</div>
          {onLogout && (
            <button className="logout-btn" type="button" onClick={onLogout}>
              Log out
            </button>
          )}
        </div>
      </header>

      <div className={`dashboard-content ${anim}`}>
        {reminderVisible && (
          <div className="anim-item reminder-banner">
            <div className="reminder-text">
              <strong>Behind pace for today</strong>
              <span>
                You're at {consumed}g of {DAILY_GOAL}g — add one high-protein meal to get back on track.
              </span>
            </div>
            <div className="reminder-actions">
              <button className="reminder-open-btn" type="button" onClick={openPicker}>
                Add meal
              </button>
              {"Notification" in window && (
                <button className="reminder-mute-btn" type="button" onClick={enableReminderNotifications}>
                  Notify me
                </button>
              )}
              <button className="reminder-close-btn" type="button" onClick={dismissReminder} aria-label="Dismiss">
                ×
              </button>
            </div>
          </div>
        )}
        {bodyStats && (
          <div className="body-stats-bar">
            <span>{bodyStats}</span>
            <span className="body-stats-note">from your profile</span>
          </div>
        )}

        <PromoBanner onScanBarcode={() => { setShowPicker(true); setMainTab("barcode"); }} />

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
                <strong>{calories}</strong>
                <span>kcal</span>
              </div>
              <div className="macro-pill">
                <strong>{displayConsumed}g</strong>
                <span>Protein</span>
              </div>
              <div className="macro-pill">
                <strong>{Math.round(carbs * 10) / 10}g</strong>
                <span>Carbs</span>
              </div>
              <div className="macro-pill">
                <strong>{Math.round(fat * 10) / 10}g</strong>
                <span>Fat</span>
              </div>
              <div className="macro-pill">
                <strong>{Math.round(fiber * 10) / 10}g</strong>
                <span>Fiber</span>
              </div>
              <div className="macro-pill">
                <strong>{streak}</strong>
                <span>Streak</span>
              </div>
              <div className="macro-pill">
                <strong>{DAILY_GOAL}g</strong>
                <span>Goal</span>
              </div>
            </div>
          </div>
        </div>

        {quickRecents.length > 0 && (
          <div className="anim-item quick-add">
            <div className="quick-add-title">
              <span>Quick add</span>
            </div>
            <div className="quick-add-chips">
              {quickRecents.map((f) => (
                <button
                  key={`${f.name}-${f.category}`}
                  className="quick-chip"
                  type="button"
                  onClick={() => quickAdd(f)}
                >
                  <span className="quick-chip-name">{f.name}</span>
                  <span className="quick-chip-meta">{f.protein}g protein</span>
                </button>
              ))}
            </div>
          </div>
        )}

        <div className="anim-item section-title">
          <h3>Today's meals</h3>
          <div className="section-actions">
            <button
              className={`stats-btn${showValue ? " active" : ""}`}
              type="button"
              onClick={() => setShowValue((v) => !v)}
            >
              Value
            </button>
            <button
              className={`stats-btn${showStats ? " active" : ""}`}
              type="button"
              onClick={() => setShowStats((v) => !v)}
            >
              Stats
            </button>
            <button className="add-meal-btn" type="button" onClick={openPicker}>
              + Add meal
            </button>
          </div>
        </div>

        {showValue && (
          <div className="anim-item stats-panel-wrap">
            <Leaderboard userId={userId || ""} />
          </div>
        )}

        {showStats && (
          <div className="anim-item stats-panel-wrap">
            <StatsPanel
              userId={userId || ""}
              goal={DAILY_GOAL}
              dailyTotal={consumed}
              todayMeals={meals}
            />
          </div>
        )}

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
          <div className="anim-item meal-groups">
            {mealTypeOrder.map((type) => {
              const group = groupedMeals[type];
              if (group.length === 0) return null;
              return (
                <div className="meal-group" key={type}>
                  <div className="meal-group-header">
                    <h4>{mealTypeLabels[type]}</h4>
                    <span>{group.reduce((s, m) => s + (m.protein || 0), 0)}g protein</span>
                  </div>
                  <div className="meal-list">
                    {group.map((m) => (
                      <div className="meal-card" key={m.id}>
                        {m.image ? (
                          <img className="meal-thumb" src={m.image} alt={m.name} />
                        ) : (
                          <div className="meal-thumb meal-thumb-fallback" />
                        )}
                        <div className="meal-info">
                          <strong>{m.name}</strong>
                          <span>
                            {m.category} · {m.protein}g protein
                            {m.calories ? ` · ${m.calories} kcal` : ""}
                            {m.carbs !== undefined ? ` · C:${m.carbs}g` : ""}
                            {m.fat !== undefined ? ` · F:${m.fat}g` : ""}
                          </span>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              );
            })}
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
                <div className="meal-tabs">
                  <button
                    type="button"
                    className={mainTab === "recent" ? "meal-tab active" : "meal-tab"}
                    onClick={() => setMainTab("recent")}
                  >
                    Recent
                  </button>
                  <button
                    type="button"
                    className={mainTab === "custom" ? "meal-tab active" : "meal-tab"}
                    onClick={() => setMainTab("custom")}
                  >
                    My Meals
                  </button>
                  <button
                    type="button"
                    className={mainTab === "meals" ? "meal-tab active" : "meal-tab"}
                    onClick={() => setMainTab("meals")}
                  >
                    Recipes
                  </button>
                  <button
                    type="button"
                    className={mainTab === "search" ? "meal-tab active" : "meal-tab"}
                    onClick={() => setMainTab("search")}
                  >
                    Search
                  </button>
                  <button
                    type="button"
                    className={mainTab === "scan" ? "meal-tab active" : "meal-tab"}
                    onClick={() => setMainTab("scan")}
                  >
                    Photo
                  </button>
                  <button
                    type="button"
                    className={mainTab === "barcode" ? "meal-tab active" : "meal-tab"}
                    onClick={() => setMainTab("barcode")}
                  >
                    Barcode
                  </button>
                </div>

                {mainTab === "recent" ? (
                  <RecentFoods userId={userId || ""} onAdd={addScannedMeal} />
                ) : mainTab === "custom" ? (
                  <CustomMeals userId={userId || ""} onAdd={addScannedMeal} />
                ) : mainTab === "scan" ? (
                  <CalorieScanner onAdd={addScannedMeal} />
                ) : mainTab === "barcode" ? (
                  <BarcodeScanner onAdd={addScannedMeal} />
                ) : mainTab === "search" ? (
                  <FoodSearch onAdd={addScannedMeal} />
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
              </>
            )}
          </div>
        </div>
      )}

      {undoMeal && (
        <div className="undo-toast">
          <span>Added {undoMeal.name}</span>
          <button type="button" onClick={undoLastAdd}>
            Undo
          </button>
        </div>
      )}

      <LegalFooter
        onOpenLegal={onOpenLegal || (() => {})}
        onOpenCookieSettings={onOpenCookieSettings || (() => {})}
      />
    </div>
  );
}

export default Dashboard;
