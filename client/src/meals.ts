// localStorage-backed storage for the meals logged today.
// Data is scoped per user id so different accounts never see each other's meals.

export interface LoggedMeal {
  id: string;
  name: string;
  protein: number; // grams
  image: string;
  category: string;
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

export function addTodayMeal(userId: string, meal: LoggedMeal): LoggedMeal[] {
  const store = read(userId);
  const key = todayKey();
  const list = store[key] || [];
  store[key] = [meal, ...list];
  localStorage.setItem(keyFor(userId), JSON.stringify(store));
  return store[key];
}

export function totalProtein(meals: LoggedMeal[]): number {
  return meals.reduce((sum, m) => sum + (m.protein || 0), 0);
}
