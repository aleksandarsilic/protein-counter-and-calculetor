import { useState, useEffect } from "react";
import {
  getCustomMeals,
  addCustomMeal,
  deleteCustomMeal,
  calcForGrams,
  CustomMeal,
} from "./customMealsData";
import { LoggedMeal } from "./meals";
import "./CustomMeals.css";

interface CustomMealsProps {
  userId: string;
  onAdd: (meal: LoggedMeal) => void;
}

function CustomMeals({ userId, onAdd }: CustomMealsProps) {
  const [meals, setMeals] = useState<CustomMeal[]>([]);
  const [showForm, setShowForm] = useState(false);
  const [name, setName] = useState("");
  const [calories, setCalories] = useState("");
  const [protein, setProtein] = useState("");
  const [category, setCategory] = useState("Custom");
  const [grams, setGrams] = useState<{ [id: string]: string }>({});
  const [addedId, setAddedId] = useState<string | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    setMeals(getCustomMeals(userId));
  }, [userId]);

  function handleCreate() {
    setError("");
    const cal = parseInt(calories, 10);
    const pro = parseFloat(protein);
    if (!name.trim()) { setError("Name is required."); return; }
    if (!cal || cal <= 0) { setError("Enter valid calories per 100g."); return; }
    if (isNaN(pro) || pro < 0) { setError("Enter valid protein per 100g."); return; }

    const updated = addCustomMeal(userId, {
      name: name.trim(),
      caloriesPer100g: cal,
      proteinPer100g: pro,
      category: category.trim() || "Custom",
    });
    setMeals(updated);
    setName("");
    setCalories("");
    setProtein("");
    setCategory("Custom");
    setShowForm(false);
  }

  function handleDelete(id: string) {
    setMeals(deleteCustomMeal(userId, id));
  }

  function getGrams(id: string): number {
    return parseFloat(grams[id]) || 100;
  }

  function handleAdd(meal: CustomMeal) {
    const g = getGrams(meal.id);
    const { calories: cal, protein: pro } = calcForGrams(meal, g);
    const logged: LoggedMeal = {
      id: `custom-${meal.id}-${Date.now()}`,
      name: meal.name,
      protein: pro,
      image: "",
      category: meal.category,
      calories: cal,
    };
    onAdd(logged);
    setAddedId(meal.id);
    setTimeout(() => setAddedId(null), 700);
  }

  return (
    <div className="custom-meals">
      {!showForm ? (
        <button
          type="button"
          className="custom-create-btn"
          onClick={() => setShowForm(true)}
        >
          + Create a custom meal
        </button>
      ) : (
        <div className="custom-form">
          <h4>Create a custom meal</h4>
          <div className="custom-form-row">
            <label>
              Name
              <input
                type="text"
                placeholder="e.g. My oatmeal bowl"
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            </label>
          </div>
          <div className="custom-form-row three">
            <label>
              kcal / 100g
              <input
                type="number"
                min="0"
                placeholder="350"
                value={calories}
                onChange={(e) => setCalories(e.target.value)}
              />
            </label>
            <label>
              Protein / 100g (g)
              <input
                type="number"
                min="0"
                step="0.1"
                placeholder="12"
                value={protein}
                onChange={(e) => setProtein(e.target.value)}
              />
            </label>
            <label>
              Category
              <input
                type="text"
                placeholder="Custom"
                value={category}
                onChange={(e) => setCategory(e.target.value)}
              />
            </label>
          </div>
          {error && <p className="custom-error">{error}</p>}
          <div className="custom-form-actions">
            <button type="button" className="custom-save" onClick={handleCreate}>
              Save
            </button>
            <button
              type="button"
              className="custom-cancel"
              onClick={() => { setShowForm(false); setError(""); }}
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      {meals.length === 0 && !showForm ? (
        <div className="custom-empty">
          <p>No custom meals yet.</p>
          <span>Create one above to log it in one tap.</span>
        </div>
      ) : (
        <div className="custom-list">
          {meals.map((meal) => {
            const g = getGrams(meal.id);
            const { calories: cal, protein: pro } = calcForGrams(meal, g);
            return (
              <div
                className={`custom-item${addedId === meal.id ? " added" : ""}`}
                key={meal.id}
              >
                <div className="custom-item-info">
                  <strong>{meal.name}</strong>
                  <span className="custom-item-meta">
                    {meal.caloriesPer100g} kcal · {meal.proteinPer100g}g protein / 100g
                    {meal.category ? ` · ${meal.category}` : ""}
                  </span>
                </div>
                <div className="custom-item-portion">
                  <input
                    type="number"
                    min="10"
                    step="10"
                    value={grams[meal.id] || "100"}
                    onChange={(e) =>
                      setGrams({ ...grams, [meal.id]: e.target.value })
                    }
                  />
                  <span className="custom-grams-label">g</span>
                </div>
                <div className="custom-item-result">
                  {cal} kcal · {pro}g
                </div>
                <button
                  type="button"
                  className="custom-add"
                  onClick={() => handleAdd(meal)}
                  disabled={addedId === meal.id}
                >
                  {addedId === meal.id ? "Added" : "Add"}
                </button>
                <button
                  type="button"
                  className="custom-delete"
                  onClick={() => handleDelete(meal.id)}
                  aria-label="Delete"
                >
                  ×
                </button>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

export default CustomMeals;
