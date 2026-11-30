import { useEffect, useState } from "react";
import { getAllDays, totalProtein, LoggedMeal } from "./meals";
import {
  weeklyAverage,
  currentStreak,
  densityScore,
  densityLabel,
  DaySummary,
} from "./analytics";
import { toCsv, toJson, download } from "./exportData";
import "./StatsPanel.css";

interface StatsPanelProps {
  userId: string;
  goal: number;
  dailyTotal: number;
  todayMeals: LoggedMeal[];
}

const DAY_LABELS = ["S", "M", "T", "W", "T", "F", "S"];

function StatsPanel({ userId, goal, dailyTotal, todayMeals }: StatsPanelProps) {
  const [days, setDays] = useState<DaySummary[]>([]);
  const [average, setAverage] = useState(0);
  const [completed, setCompleted] = useState(0);
  const [streak, setStreak] = useState(0);

  useEffect(() => {
    if (!userId) return;
    const wa = weeklyAverage(userId, goal);
    setDays(wa.days);
    setAverage(wa.average);
    setCompleted(wa.completed);
    setStreak(currentStreak(userId, goal));
  }, [userId, goal, dailyTotal]);

  // Per-meal breakdown sorted by protein, most to least.
  const breakdown = [...todayMeals].sort((a, b) => (b.protein || 0) - (a.protein || 0));
  const maxProtein = breakdown.length ? Math.max(...breakdown.map((m) => m.protein || 0)) : 1;

  return (
    <div className="stats-panel">
      <div className="stats-section export-section">
        <h4>Export your data</h4>
        <p className="stats-sub">
          Download your full meal history for backups, spreadsheets, or a coach.
        </p>
        <div className="export-actions">
          <button type="button" onClick={() => download("protein-meals.csv", toCsv(userId), "text/csv")}>
            CSV
          </button>
          <button type="button" onClick={() => download("protein-meals.json", toJson(userId), "application/json")}>
            JSON
          </button>
        </div>
        <p className="stats-sub sync-note">
          Connecting to fitness trackers (Apple Health, Google Fit, Fitbit) needs official API
          credentials from each provider — this app is ready for it, but the connection keys have
          not been set up yet.
        </p>
      </div>

      <div className="stats-highlights">
        <div className="stat-box">
          <strong className="stat-num">{streak}</strong>
          <span className="stat-label">Day streak</span>
        </div>
        <div className="stat-box">
          <strong className="stat-num">{average}g</strong>
          <span className="stat-label">7-day average</span>
        </div>
        <div className="stat-box">
          <strong className="stat-num">{dailyTotal}g</strong>
          <span className="stat-label">Today</span>
        </div>
      </div>

      <div className="stats-section">
        <h4>Weekly view</h4>
        <p className="stats-sub">
          {completed} day{completed === 1 ? "" : "s"} logged in the past week. Average of {average}g
          {goal ? ` vs a ${goal}g goal` : ""} — smooths out one bad day.
        </p>
        <div className="week-bars">
          {days.map((d, i) => {
            const max = Math.max(goal, ...days.map((x) => x.protein));
            const h = d.protein > 0 ? (d.protein / max) * 100 : 0;
            return (
              <div className="week-day" key={d.date}>
                <span className="week-val">
                  {d.protein > 0 ? `${d.protein}` : "–"}
                </span>
                <div className="week-bar-wrap">
                  <div
                    className={`week-bar${d.metGoal ? " met" : ""}${d.protein === 0 ? " empty" : ""}`}
                    style={{ height: `${Math.max(h, 4)}%` }}
                  />
                </div>
                <span className="week-label">{DAY_LABELS[i]}</span>
              </div>
            );
          })}
        </div>
        <div className="week-legend">
          <span className="legend-dot met" /> Met goal
          <span className="legend-dot" /> Below
          <span className="legend-dot empty" /> No data
        </div>
      </div>

      <div className="stats-section">
        <h4>Today's breakdown</h4>
        <p className="stats-sub">
          Protein per meal, to help you spread intake instead of front- or back-loading it.
        </p>
        {breakdown.length === 0 ? (
          <p className="stats-empty">Log some meals to see your breakdown.</p>
        ) : (
          <div className="breakdown-list">
            {breakdown.map((m, i) => {
              const pct = dailyTotal ? Math.round(((m.protein || 0) / dailyTotal) * 100) : 0;
              const score = densityScore(m);
              return (
                <div className="breakdown-item" key={m.id}>
                  <div className="breakdown-top">
                    <strong>{m.name}</strong>
                    <span className="breakdown-grams">{m.protein}g · {pct}%</span>
                  </div>
                  <div className="breakdown-bar">
                    <div
                      className="breakdown-fill"
                      style={{ width: `${(m.protein || 0) / maxProtein * 100}%` }}
                    />
                  </div>
                  <div className="breakdown-meta">
                    <span>{m.calories ? `${m.calories} kcal` : "no kcal"}</span>
                    {m.calories ? (
                      <span className={`density density-${densityLabel(score).toLowerCase().replace(" ", "-")}`}>
                        {densityScore(m)}g protein / 100 kcal · {densityLabel(score)}
                      </span>
                    ) : null}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}

export default StatsPanel;
