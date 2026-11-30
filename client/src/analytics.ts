// Computes protein analytics that need history across multiple days.

import { LoggedMeal, getAllDays, totalProtein } from "./meals";

export interface DaySummary {
  date: string;
  protein: number;
  metGoal: boolean;
}

// Density score: grams of protein per 100 kcal. Higher is better.
// A great score is roughly >= 10 (lots of protein for few calories).
export function densityScore(meal: LoggedMeal): number {
  if (!meal.calories || meal.calories <= 0) return 0;
  return Math.round((meal.protein / meal.calories) * 100 * 10) / 10;
}

export function densityLabel(score: number): string {
  if (score >= 15) return "Excellent";
  if (score >= 10) return "High";
  if (score >= 6) return "Good";
  if (score > 0) return "Low";
  return "No data";
}

// A 7-day view ending today. Completed days are those with any logged meals.
// The weekly average is computed over days that have data (smooths a bad day).
export function weeklyAverage(userId: string, goal: number): { days: DaySummary[]; average: number; completed: number } {
  const all = getAllDays(userId);
  const byDate = new Map(all.map((d) => [d.date, d.meals]));

  const days: DaySummary[] = [];
  for (let i = 6; i >= 0; i--) {
    const d = new Date();
    d.setDate(d.getDate() - i);
    const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(
      d.getDate()
    ).padStart(2, "0")}`;
    const meals = byDate.get(key) || [];
    const protein = totalProtein(meals);
    days.push({ date: key, protein, metGoal: protein >= goal });
  }

  const withData = days.filter((d) => d.protein > 0);
  const average = withData.length
    ? Math.round((withData.reduce((s, d) => s + d.protein, 0) / withData.length) * 10) / 10
    : 0;

  return { days, average, completed: withData.length };
}

// Current streak: consecutive days (ending today or yesterday) where the goal was met.
export function currentStreak(userId: string, goal: number): number {
  const all = getAllDays(userId);
  const byDate = new Map(all.map((d) => [d.date, totalProtein(d.meals)]));

  const today = new Date();
  let cursor = new Date(today);

  // If today isn't met yet, start checking from yesterday so the streak isn't
  // broken by an in-progress day.
  const todayKey = dateKey(today);
  if (!(byDate.get(todayKey) ?? 0 >= goal)) {
    cursor = new Date(today);
    cursor.setDate(cursor.getDate() - 1);
  }

  let streak = 0;
  while (true) {
    const key = dateKey(cursor);
    const protein = byDate.get(key) ?? 0;
    if (protein >= goal) {
      streak += 1;
      cursor.setDate(cursor.getDate() - 1);
    } else {
      break;
    }
  }
  return streak;
}

function dateKey(d: Date): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(
    d.getDate()
  ).padStart(2, "0")}`;
}
