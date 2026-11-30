// User-created custom meals. Saved per user so they can re-add their
// own frequent meals in one tap with a portion size of their choosing.

export interface CustomMeal {
  id: string;
  name: string;
  caloriesPer100g: number;
  proteinPer100g: number;
  category: string;
  createdAt: number;
}

function keyFor(userId: string): string {
  return `protein.custom.${userId}`;
}

function read(userId: string): CustomMeal[] {
  try {
    const raw = localStorage.getItem(keyFor(userId));
    return raw ? (JSON.parse(raw) as CustomMeal[]) : [];
  } catch {
    return [];
  }
}

function write(userId: string, list: CustomMeal[]): void {
  localStorage.setItem(keyFor(userId), JSON.stringify(list));
}

export function getCustomMeals(userId: string): CustomMeal[] {
  return read(userId).sort((a, b) => b.createdAt - a.createdAt);
}

export function addCustomMeal(userId: string, meal: Omit<CustomMeal, "id" | "createdAt">): CustomMeal[] {
  const list = read(userId);
  const entry: CustomMeal = {
    ...meal,
    id: `custom-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
    createdAt: Date.now(),
  };
  list.push(entry);
  write(userId, list);
  return list;
}

export function deleteCustomMeal(userId: string, id: string): CustomMeal[] {
  const list = read(userId).filter((m) => m.id !== id);
  write(userId, list);
  return list;
}

// Calculate calories and protein for a given gram amount.
export function calcForGrams(
  meal: CustomMeal,
  grams: number
): { calories: number; protein: number } {
  const factor = grams / 100;
  return {
    calories: Math.round(meal.caloriesPer100g * factor),
    protein: Math.round(meal.proteinPer100g * factor * 10) / 10,
  };
}
