// localStorage-backed storage for the meals logged today.
// Data is scoped per user id so different accounts never see each other's meals.

export type MealType = "breakfast" | "lunch" | "dinner" | "snack" | "other";

export interface LoggedMeal {
  id: string;
  name: string;
  protein: number; // grams
  image: string;
  category: string;
  calories?: number; // kcal, when provided (e.g. from photo scan)
  carbs?: number;
  fat?: number;
  fiber?: number;
  mealType?: MealType;
}

function keyFor(userId: string): string {
  return `protein.meals.${userId}`;
}

function todayKey(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(
    d.getDate()
  ).padStart(2, "0")}`;
}

interface Stored {
  [date: string]: LoggedMeal[];
}

function read(userId: string): Stored {
  try {
    const raw = localStorage.getItem(keyFor(userId));
    return raw ? (JSON.parse(raw) as Stored) : {};
  } catch {
    return {};
  }
}

export function getTodayMeals(userId: string): LoggedMeal[] {
  return read(userId)[todayKey()] || [];
}

// Returns all logged days as { date: "YYYY-MM-DD", meals } sorted by date.
export function getAllDays(userId: string): { date: string; meals: LoggedMeal[] }[] {
  const store = read(userId);
  return Object.keys(store)
    .sort()
    .map((date) => ({ date, meals: store[date] || [] }))
    .filter((d) => d.meals.length > 0);
}

export function addTodayMeal(userId: string, meal: LoggedMeal): LoggedMeal[] {
  const store = read(userId);
  const key = todayKey();
  const list = store[key] || [];
  store[key] = [meal, ...list];
  localStorage.setItem(keyFor(userId), JSON.stringify(store));
  return store[key];
}

// Removes a meal by id from today's log (used by the quick-add undo toast).
export function removeTodayMeal(userId: string, id: string): LoggedMeal[] {
  const store = read(userId);
  const key = todayKey();
  const list = store[key] || [];
  store[key] = list.filter((m) => m.id !== id);
  localStorage.setItem(keyFor(userId), JSON.stringify(store));
  return store[key];
}

export function totalProtein(meals: LoggedMeal[]): number {
  return meals.reduce((sum, m) => sum + (m.protein || 0), 0);
}

export function totalCalories(meals: LoggedMeal[]): number {
  return meals.reduce((sum, m) => sum + (m.calories || 0), 0);
}

export function totalCarbs(meals: LoggedMeal[]): number {
  return meals.reduce((sum, m) => sum + (m.carbs || 0), 0);
}

export function totalFat(meals: LoggedMeal[]): number {
  return meals.reduce((sum, m) => sum + (m.fat || 0), 0);
}

export function totalFiber(meals: LoggedMeal[]): number {
  return meals.reduce((sum, m) => sum + (m.fiber || 0), 0);
}

export function groupMealsByType(meals: LoggedMeal[]): Record<MealType, LoggedMeal[]> {
  const groups: Record<MealType, LoggedMeal[]> = {
    breakfast: [],
    lunch: [],
    dinner: [],
    snack: [],
    other: [],
  };
  for (const meal of meals) {
    const type = meal.mealType || "other";
    if (groups[type]) {
      groups[type].push(meal);
    } else {
      groups.other.push(meal);
    }
  }
  return groups;
}
