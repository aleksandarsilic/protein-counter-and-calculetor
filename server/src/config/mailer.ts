import nodemailer from "nodemailer";
import { CREDENTIALS } from "./credentials.js";

const transporter = nodemailer.createTransport({
  service: "gmail",
  auth: {
    user: CREDENTIALS.EMAIL_USER,
    pass: CREDENTIALS.EMAIL_APP_PASSWORD,
  },
});

export async function sendVerificationEmail(to: string, code: string): Promise<void> {
  // In a dev environment without Gmail credentials set, just print the code in
  // the console so the app doesn't fail when email sending is unavailable.
  if (!CREDENTIALS.EMAIL_USER || !CREDENTIALS.EMAIL_APP_PASSWORD) {
    console.log(`[dev] Verification code for ${to}: ${code}`);
    return;
  }

  await transporter.sendMail({
    from: `"Protein Calculator and Counter" <${CREDENTIALS.EMAIL_USER}>`,
    to,
    subject: "Your verification code",
    html: `
      <div style="font-family: sans-serif; max-width: 400px; margin: 0 auto;">
        <h2 style="color: #3D2B1F;">Verify your email</h2>
        <p>Enter this code in the app to finish your registration:</p>
        <div style="font-size: 32px; font-weight: bold; letter-spacing: 8px; color: #8B5A3C; margin: 20px 0;">
          ${code}
        </div>
        <p style="color: #9C8776; font-size: 13px;">The code expires in 10 minutes.</p>
      </div>
    `,
  });
}
