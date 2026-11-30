import { useEffect, useState } from "react";
import {
  cancelSubscription,
  createTeam,
  getSubscription,
  getTeam,
  addTeamMeal,
  listPlans,
  subscribe,
  type Entitlements,
  type Plan,
  type SubscriptionInfo,
  type Team,
} from "./api";
import "./Settings.css";

interface SettingsProps {
  email?: string;
  fullName?: string;
  authToken: string;
  onBack: () => void;
  onOpenLegal?: (page: "privacy" | "terms" | "refund") => void;
  onDeleteAccount?: () => Promise<void> | void;
}

export default function Settings({
  email,
  fullName,
  authToken,
  onBack,
  onOpenLegal,
  onDeleteAccount,
}: SettingsProps) {
  const [plans, setPlans] = useState<Plan[]>([]);
  const [subscription, setSubscription] = useState<SubscriptionInfo | null>(null);
  const [entitlements, setEntitlements] = useState<Entitlements | null>(null);
  const [team, setTeam] = useState<Team | null>(null);
  const [teamName, setTeamName] = useState("");
  const [mealName, setMealName] = useState("");
  const [mealProtein, setMealProtein] = useState("");
  const [loading, setLoading] = useState(true);
  const [busyPlan, setBusyPlan] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [confirmDeleteOpen, setConfirmDeleteOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);

  const currentPlanId = subscription?.planId ?? "free";

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const [catalog, sub, teamState] = await Promise.all([
          listPlans(),
          getSubscription(authToken),
          getTeam(authToken).catch(() => ({ team: null as Team | null })),
        ]);
        if (cancelled) return;
        setPlans(catalog.plans);
        setSubscription(sub.subscription);
        setEntitlements(sub.entitlements);
        setTeam(teamState.team);
      } catch (err) {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : "Could not load your plan.");
        }
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [authToken]);

  async function changePlan(planId: string) {
    if (planId === currentPlanId) return;
    setError("");
    setNotice("");
    setBusyPlan(planId);
    try {
      await subscribe(authToken, planId);
      const sub = await getSubscription(authToken);
      setSubscription(sub.subscription);
      setEntitlements(sub.entitlements);
      setNotice(
        planId === "free"
          ? "You are on the Free plan."
          : `You are now on the ${sub.plan?.name ?? planId} plan.`,
      );
      const teamState = await getTeam(authToken).catch(() => ({ team: null as Team | null }));
      setTeam(teamState.team);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not change your plan.");
    } finally {
      setBusyPlan(null);
    }
  }

  async function cancelPlan() {
    setError("");
    setNotice("");
    setBusyPlan("cancel");
    try {
      await cancelSubscription(authToken);
      const sub = await getSubscription(authToken);
      setSubscription(sub.subscription);
      setEntitlements(sub.entitlements);
      setNotice("Your subscription was canceled. You are on the Free plan.");
      setTeam(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not cancel your subscription.");
    } finally {
      setBusyPlan(null);
    }
  }

  async function handleCreateTeam() {
    setError("");
    setNotice("");
    if (!teamName.trim()) {
      setError("Enter a team name.");
      return;
    }
    try {
      const result = await createTeam(authToken, teamName.trim());
      setTeam(result.team);
      setTeamName("");
      setNotice("Team created.");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not create the team.");
    }
  }

  async function handleAddTeamMeal() {
    setError("");
    setNotice("");
    if (!mealName.trim()) {
      setError("Enter a meal name.");
      return;
    }
    try {
      const result = await addTeamMeal(authToken, {
        name: mealName.trim(),
        protein: parseFloat(mealProtein) || 0,
      });
      setTeam(result.team);
      setMealName("");
      setMealProtein("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not add the meal.");
    }
  }

  async function handleDelete() {
    if (!onDeleteAccount) return;
    setDeleting(true);
    try {
      await onDeleteAccount();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not delete the account.");
      setDeleting(false);
      setConfirmDeleteOpen(false);
    }
  }

  return (
    <div className="settings-page">
      <header className="settings-header">
        <button type="button" className="settings-back" onClick={onBack}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            <path d="M15 18l-6-6 6-6" />
          </svg>
          Back
        </button>
        <span className="settings-title">Settings</span>
        <span className="settings-spacer" />
      </header>

      <div className="settings-body">
        {error && <p className="settings-message settings-error">{error}</p>}
        {notice && <p className="settings-message settings-notice">{notice}</p>}

        {/* Account ------------------------------------------------------- */}
        <section className="settings-card">
          <h2>Account</h2>
          <div className="settings-rows">
            <div className="settings-row">
              <span className="settings-row-label">Name</span>
              <span className="settings-row-value">{fullName || "—"}</span>
            </div>
            <div className="settings-row">
              <span className="settings-row-label">Email</span>
              <span className="settings-row-value">{email || "—"}</span>
            </div>
          </div>
        </section>

        {/* Plan ---------------------------------------------------------- */}
        <section className="settings-card">
          <h2>Plan</h2>
          <p className="settings-note">
            {loading
              ? "Loading your plan…"
              : `You are on the ${planLabel(plans, currentPlanId)} plan.`}
          </p>

          <div className="plan-grid">
            {plans.map((plan) => {
              const active = plan.id === currentPlanId;
              return (
                <div className={`plan-card${active ? " active" : ""}`} key={plan.id}>
                  <div className="plan-card-head">
                    <strong>{plan.name}</strong>
                    <span className="plan-price">
                      {plan.priceLabel}
                      {plan.priceCents > 0 && <small>/{plan.interval}</small>}
                    </span>
                  </div>
                  <ul className="plan-features">
                    {plan.features.map((feature) => (
                      <li key={feature}>{feature}</li>
                    ))}
                  </ul>
                  {active ? (
                    <button type="button" className="plan-btn current" disabled>
                      Current plan
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="plan-btn"
                      onClick={() => changePlan(plan.id)}
                      disabled={busyPlan !== null}
                    >
                      {busyPlan === plan.id
                        ? "Switching…"
                        : plan.priceCents > 0
                        ? `Choose ${plan.name}`
                        : "Downgrade to Free"}
                    </button>
                  )}
                </div>
              );
            })}
          </div>

          {entitlements && (
            <p className="settings-fine">
              Free includes up to {entitlements.customMeals || "unlimited"} custom meals and{" "}
              {entitlements.historyDays || "unlimited"} days of history. Paid plans lift these
              limits and unlock the tools below.
            </p>
          )}

          {currentPlanId !== "free" && (
            <button
              type="button"
              className="settings-link-btn"
              onClick={cancelPlan}
              disabled={busyPlan !== null}
            >
              {busyPlan === "cancel" ? "Canceling…" : "Cancel subscription"}
            </button>
          )}
          <p className="settings-fine">
            Plans are billed monthly. This build does not process payments — the buttons enroll you
            locally so the features can be evaluated.
          </p>
        </section>

        {/* Team (Team plan) --------------------------------------------- */}
        <section className="settings-card">
          <h2>Team</h2>
          {!entitlements?.team && (
            <p className="settings-note">
              Sharing meals with a team is part of the Team plan. Upgrade to create or join a team.
            </p>
          )}
          {entitlements?.team && !team && (
            <div className="settings-inline">
              <input
                type="text"
                placeholder="Team name"
                value={teamName}
                onChange={(e) => setTeamName(e.target.value)}
              />
              <button type="button" className="plan-btn" onClick={handleCreateTeam}>
                Create team
              </button>
            </div>
          )}
          {entitlements?.team && team && (
            <>
              <p className="settings-note">
                <strong>{team.name}</strong> · {team.members.length} member
                {team.members.length === 1 ? "" : "s"}
              </p>
              <ul className="team-members">
                {team.members.map((member) => (
                  <li key={member.user_id}>
                    {member.full_name || member.email}
                    <span className="team-role">{member.role}</span>
                  </li>
                ))}
              </ul>

              <div className="settings-inline">
                <input
                  type="text"
                  placeholder="Meal name"
                  value={mealName}
                  onChange={(e) => setMealName(e.target.value)}
                />
                <input
                  type="number"
                  className="settings-num"
                  placeholder="Protein (g)"
                  value={mealProtein}
                  onChange={(e) => setMealProtein(e.target.value)}
                />
                <button type="button" className="plan-btn" onClick={handleAddTeamMeal}>
                  Share meal
                </button>
              </div>
              {team.meals.length > 0 && (
                <ul className="team-meals">
                  {team.meals.map((meal) => (
                    <li key={meal.id}>
                      <span>{meal.name}</span>
                      <span>{Math.round(meal.protein)}g protein</span>
                    </li>
                  ))}
                </ul>
              )}
            </>
          )}
        </section>

        {/* Privacy / account deletion ----------------------------------- */}
        <section className="settings-card">
          <h2>Privacy</h2>
          <p className="settings-note">
            Your meals are stored on this device. Deleting your account removes your profile and
            sign-in from our servers, and cannot be undone.
          </p>
          <button
            type="button"
            className="settings-danger-btn"
            onClick={() => setConfirmDeleteOpen(true)}
          >
            Delete account
          </button>
          {onOpenLegal && (
            <div className="settings-legal-links">
              <button type="button" onClick={() => onOpenLegal("privacy")}>
                Privacy policy
              </button>
              <button type="button" onClick={() => onOpenLegal("terms")}>
                Terms
              </button>
            </div>
          )}
        </section>
      </div>

      {confirmDeleteOpen && (
        <div className="settings-modal-backdrop" onClick={() => setConfirmDeleteOpen(false)}>
          <div className="settings-modal" onClick={(e) => e.stopPropagation()}>
            <h3>Delete your account?</h3>
            <p>
              This removes your profile, meals, and sessions from our servers immediately. This
              cannot be undone.
            </p>
            <div className="settings-modal-actions">
              <button
                type="button"
                className="plan-btn current"
                onClick={() => setConfirmDeleteOpen(false)}
                disabled={deleting}
              >
                Keep account
              </button>
              <button
                type="button"
                className="settings-danger-btn"
                onClick={handleDelete}
                disabled={deleting}
              >
                {deleting ? "Deleting…" : "Delete account"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function planLabel(plans: Plan[], planId: string): string {
  return plans.find((p) => p.id === planId)?.name ?? planId;
}
