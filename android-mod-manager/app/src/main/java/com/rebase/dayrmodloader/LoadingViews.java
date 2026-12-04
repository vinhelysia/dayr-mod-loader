package com.rebase.dayrmodloader;

import android.animation.ValueAnimator;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.ColorFilter;
import android.graphics.LinearGradient;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.drawable.ClipDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.LayerDrawable;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.animation.LinearInterpolator;
import android.widget.ProgressBar;

/**
 * Hardware-friendly tactical loading indicators matching the Windows PC Launcher:
 * rotating gold/sand arc spinners, cascading shimmer skeleton mod cards,
 * indeterminate sweeping shimmer strips, thumbnail shimmer placeholders,
 * and styled tactical horizontal progress bars.
 */
public final class LoadingViews {
    private static final int COL_PANEL = Color.parseColor("#141518");
    private static final int COL_BORDER = Color.parseColor("#3B372C");
    private static final int COL_SAND = Color.parseColor("#C8A86B");
    private static final int COL_SAND_BRIGHT = Color.parseColor("#EAD19C");
    private static final int COL_TRACK = Color.parseColor("#1D1C18");
    private static final int COL_SKEL_BASE = Color.parseColor("#1E222A");
    private static final int COL_SKEL_HIGHLIGHT = Color.parseColor("#39404F");

    private LoadingViews() {}

    private static float dp(Context ctx, float v) {
        return TypedValue.applyDimension(
                TypedValue.COMPLEX_UNIT_DIP, v, ctx.getResources().getDisplayMetrics());
    }

    /**
     * Smooth 60fps rotating tactical arc spinner (auto-stops when detached or hidden).
     */
    public static final class SpinnerView extends View {
        private final Paint trackPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Paint arcPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final RectF oval = new RectF();
        private final float strokePx;
        private ValueAnimator animator;
        private float phase = 0f;

        public SpinnerView(Context ctx, float sizeDp, int arcColor) {
            super(ctx);
            this.strokePx = Math.max(dp(ctx, 1.8f), dp(ctx, sizeDp * 0.11f));
            trackPaint.setStyle(Paint.Style.STROKE);
            trackPaint.setStrokeWidth(strokePx);
            trackPaint.setColor(Color.parseColor("#2B2820"));

            arcPaint.setStyle(Paint.Style.STROKE);
            arcPaint.setStrokeWidth(strokePx);
            arcPaint.setStrokeCap(Paint.Cap.ROUND);
            arcPaint.setColor(arcColor);
        }

        @Override
        protected void onAttachedToWindow() {
            super.onAttachedToWindow();
            updateAnimState();
        }

        @Override
        protected void onDetachedFromWindow() {
            stopAnim();
            super.onDetachedFromWindow();
        }

        @Override
        protected void onVisibilityChanged(View changedView, int visibility) {
            super.onVisibilityChanged(changedView, visibility);
            updateAnimState();
        }

        private void updateAnimState() {
            if (isAttachedToWindow() && getVisibility() == VISIBLE) {
                startAnim();
            } else {
                stopAnim();
            }
        }

        private void startAnim() {
            if (animator != null && animator.isRunning()) return;
            animator = ValueAnimator.ofFloat(0f, 1f);
            animator.setDuration(950L);
            animator.setInterpolator(new LinearInterpolator());
            animator.setRepeatCount(ValueAnimator.INFINITE);
            animator.addUpdateListener(a -> {
                phase = (Float) a.getAnimatedValue();
                invalidate();
            });
            animator.start();
        }

        private void stopAnim() {
            if (animator != null) {
                animator.cancel();
                animator = null;
            }
        }

        @Override
        protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            float pad = strokePx * 0.85f;
            float w = getWidth();
            float h = getHeight();
            if (w <= pad * 2 || h <= pad * 2) return;
            oval.set(pad, pad, w - pad, h - pad);
            canvas.drawOval(oval, trackPaint);

            float startAngle = phase * 360f - 90f;
            float pulse = (float) (0.5 + 0.5 * Math.sin(phase * Math.PI * 2.0));
            float sweep = 95f + 145f * pulse;
            canvas.drawArc(oval, startAngle, sweep, false, arcPaint);
        }
    }

    /**
     * Sleek indeterminate sweeping gold/sand shimmer bar for background catalog sync & APK builds.
     */
    public static final class ShimmerStripView extends View {
        private final Paint trackPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Paint sweepPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final RectF rect = new RectF();
        private final Matrix shaderMatrix = new Matrix();
        private LinearGradient gradient;
        private int lastWidth = 0;
        private ValueAnimator animator;
        private float progress = 0f;

        public ShimmerStripView(Context ctx) {
            super(ctx);
            trackPaint.setColor(COL_TRACK);
        }

        @Override
        protected void onAttachedToWindow() {
            super.onAttachedToWindow();
            updateAnim();
        }

        @Override
        protected void onDetachedFromWindow() {
            stopAnim();
            super.onDetachedFromWindow();
        }

        @Override
        protected void onVisibilityChanged(View changedView, int visibility) {
            super.onVisibilityChanged(changedView, visibility);
            updateAnim();
        }

        private void updateAnim() {
            if (isAttachedToWindow() && getVisibility() == VISIBLE) {
                if (animator == null || !animator.isRunning()) {
                    animator = ValueAnimator.ofFloat(0f, 1f);
                    animator.setDuration(1100L);
                    animator.setInterpolator(new LinearInterpolator());
                    animator.setRepeatCount(ValueAnimator.INFINITE);
                    animator.addUpdateListener(a -> {
                        progress = (Float) a.getAnimatedValue();
                        invalidate();
                    });
                    animator.start();
                }
            } else {
                stopAnim();
            }
        }

        private void stopAnim() {
            if (animator != null) {
                animator.cancel();
                animator = null;
            }
        }

        @Override
        protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            int w = getWidth();
            int h = getHeight();
            if (w <= 0 || h <= 0) return;

            float r = h * 0.5f;
            rect.set(0, 0, w, h);
            canvas.drawRoundRect(rect, r, r, trackPaint);

            float bandW = Math.max(w * 0.42f, 80f);
            if (gradient == null || lastWidth != w) {
                lastWidth = w;
                gradient = new LinearGradient(
                        0f, 0f, bandW, 0f,
                        new int[]{0x00C8A86B, COL_SAND, COL_SAND_BRIGHT, COL_SAND, 0x00C8A86B},
                        new float[]{0f, 0.25f, 0.5f, 0.75f, 1f},
                        Shader.TileMode.CLAMP);
                sweepPaint.setShader(gradient);
            }
            float tx = -bandW + progress * (w + bandW);
            shaderMatrix.reset();
            shaderMatrix.setTranslate(tx, 0f);
            gradient.setLocalMatrix(shaderMatrix);
            canvas.drawRoundRect(rect, r, r, sweepPaint);
        }
    }

    /**
     * Full mod-card skeleton with cascading shimmer across thumbnail, title, metadata, description, and buttons.
     */
    public static final class SkeletonModCardView extends View {
        private final Paint cardBgPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Paint cardStrokePaint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Paint skelPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final RectF tmp = new RectF();
        private final Matrix shaderMatrix = new Matrix();
        private final float phaseOffset;
        private LinearGradient shimmerShader;
        private int lastW = 0;
        private ValueAnimator animator;
        private float phase = 0f;

        public SkeletonModCardView(Context ctx, int cardIndex) {
            super(ctx);
            this.phaseOffset = (cardIndex * 0.14f) % 1.0f;
            cardBgPaint.setStyle(Paint.Style.FILL);
            cardBgPaint.setColor(COL_PANEL);

            cardStrokePaint.setStyle(Paint.Style.STROKE);
            cardStrokePaint.setStrokeWidth(dp(ctx, 1f));
            cardStrokePaint.setColor(COL_BORDER);
        }

        @Override
        protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
            int w = MeasureSpec.getSize(widthMeasureSpec);
            int desiredH = Math.round(dp(getContext(), 132f));
            setMeasuredDimension(w, resolveSize(desiredH, heightMeasureSpec));
        }

        @Override
        protected void onAttachedToWindow() {
            super.onAttachedToWindow();
            updateAnim();
        }

        @Override
        protected void onDetachedFromWindow() {
            stopAnim();
            super.onDetachedFromWindow();
        }

        @Override
        protected void onVisibilityChanged(View changedView, int visibility) {
            super.onVisibilityChanged(changedView, visibility);
            updateAnim();
        }

        private void updateAnim() {
            if (isAttachedToWindow() && getVisibility() == VISIBLE) {
                if (animator == null || !animator.isRunning()) {
                    animator = ValueAnimator.ofFloat(0f, 1f);
                    animator.setDuration(1250L);
                    animator.setInterpolator(new LinearInterpolator());
                    animator.setRepeatCount(ValueAnimator.INFINITE);
                    animator.addUpdateListener(a -> {
                        phase = (Float) a.getAnimatedValue();
                        invalidate();
                    });
                    animator.start();
                }
            } else {
                stopAnim();
            }
        }

        private void stopAnim() {
            if (animator != null) {
                animator.cancel();
                animator = null;
            }
        }

        @Override
        protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            Context ctx = getContext();
            int w = getWidth();
            int h = getHeight();
            if (w <= 0 || h <= 0) return;

            float pad = dp(ctx, 12f);
            float rCard = dp(ctx, 6f);
            float halfStroke = cardStrokePaint.getStrokeWidth() * 0.5f;
            tmp.set(halfStroke, halfStroke, w - halfStroke, h - halfStroke);
            canvas.drawRoundRect(tmp, rCard, rCard, cardBgPaint);
            canvas.drawRoundRect(tmp, rCard, rCard, cardStrokePaint);

            float bandW = Math.max(w * 0.55f, dp(ctx, 140f));
            if (shimmerShader == null || lastW != w) {
                lastW = w;
                shimmerShader = new LinearGradient(
                        0f, 0f, bandW, dp(ctx, 24f),
                        new int[]{COL_SKEL_BASE, COL_SKEL_HIGHLIGHT, COL_SKEL_BASE},
                        new float[]{0f, 0.5f, 1f},
                        Shader.TileMode.CLAMP);
                skelPaint.setShader(shimmerShader);
            }

            float p = (phase + phaseOffset) % 1.0f;
            float tx = -bandW + p * (w + bandW);
            shaderMatrix.reset();
            shaderMatrix.setTranslate(tx, 0f);
            shimmerShader.setLocalMatrix(shaderMatrix);

            float rSmall = dp(ctx, 4f);
            float rThumb = dp(ctx, 6f);
            float thumbSz = dp(ctx, 48f);

            // 48dp thumbnail block
            tmp.set(pad, pad, pad + thumbSz, pad + thumbSz);
            canvas.drawRoundRect(tmp, rThumb, rThumb, skelPaint);

            // Title & meta lines next to thumbnail
            float textLeft = pad + thumbSz + dp(ctx, 10f);
            float availTextW = Math.max(dp(ctx, 60f), w - pad - textLeft);
            tmp.set(textLeft, pad + dp(ctx, 5f), textLeft + availTextW * 0.62f, pad + dp(ctx, 19f));
            canvas.drawRoundRect(tmp, rSmall, rSmall, skelPaint);

            tmp.set(textLeft, pad + dp(ctx, 26f), textLeft + availTextW * 0.42f, pad + dp(ctx, 37f));
            canvas.drawRoundRect(tmp, rSmall, rSmall, skelPaint);

            // Description lines
            float descTop = pad + thumbSz + dp(ctx, 10f);
            tmp.set(pad, descTop, w - pad - dp(ctx, 18f), descTop + dp(ctx, 10f));
            canvas.drawRoundRect(tmp, rSmall, rSmall, skelPaint);

            tmp.set(pad, descTop + dp(ctx, 15f), pad + (w - 2 * pad) * 0.72f, descTop + dp(ctx, 25f));
            canvas.drawRoundRect(tmp, rSmall, rSmall, skelPaint);

            // Bottom button pills
            float btnTop = h - pad - dp(ctx, 26f);
            if (btnTop > descTop + dp(ctx, 28f)) {
                tmp.set(pad, btnTop, pad + dp(ctx, 96f), h - pad);
                canvas.drawRoundRect(tmp, rSmall, rSmall, skelPaint);

                tmp.set(pad + dp(ctx, 104f), btnTop, pad + dp(ctx, 178f), h - pad);
                canvas.drawRoundRect(tmp, rSmall, rSmall, skelPaint);
            }
        }
    }

    /**
     * Lightweight pulsing shimmer drawable used inside thumbnail boxes while remote PNG/JPG downloads.
     */
    public static final class ThumbShimmerDrawable extends Drawable {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final RectF rectF = new RectF();
        private final float radiusPx;
        private ValueAnimator animator;
        private float pulse = 0f;

        public ThumbShimmerDrawable(Context ctx, float cornerRadiusDp) {
            this.radiusPx = dp(ctx, cornerRadiusDp);
        }

        public void start() {
            if (animator != null && animator.isRunning()) return;
            animator = ValueAnimator.ofFloat(0f, 1f);
            animator.setDuration(900L);
            animator.setRepeatCount(ValueAnimator.INFINITE);
            animator.setRepeatMode(ValueAnimator.REVERSE);
            animator.addUpdateListener(a -> {
                pulse = (Float) a.getAnimatedValue();
                invalidateSelf();
            });
            animator.start();
        }

        public void stop() {
            if (animator != null) {
                animator.cancel();
                animator = null;
            }
        }

        @Override
        public void draw(Canvas canvas) {
            Rect b = getBounds();
            if (b.isEmpty()) return;
            int r = (int) (30 + 28 * pulse);
            int g = (int) (33 + 30 * pulse);
            int bl = (int) (41 + 36 * pulse);
            paint.setColor(Color.rgb(r, g, bl));
            rectF.set(b);
            canvas.drawRoundRect(rectF, radiusPx, radiusPx, paint);
        }

        @Override
        public void setAlpha(int alpha) {
            paint.setAlpha(alpha);
        }

        @Override
        public void setColorFilter(ColorFilter colorFilter) {
            paint.setColorFilter(colorFilter);
        }

        @Override
        @SuppressWarnings("deprecation")
        public int getOpacity() {
            return PixelFormat.TRANSLUCENT;
        }
    }

    /**
     * Applies a rounded dark-steel track + gold/sand fill drawable to horizontal ProgressBars.
     */
    public static void styleTacticalProgressBar(Context ctx, ProgressBar pb) {
        float r = dp(ctx, 4f);
        GradientDrawable track = new GradientDrawable();
        track.setColor(COL_TRACK);
        track.setStroke(Math.max(1, Math.round(dp(ctx, 1f))), COL_BORDER);
        track.setCornerRadius(r);

        GradientDrawable fill = new GradientDrawable(
                GradientDrawable.Orientation.LEFT_RIGHT,
                new int[]{Color.parseColor("#A8874B"), COL_SAND, COL_SAND_BRIGHT});
        fill.setCornerRadius(r);
        ClipDrawable clip = new ClipDrawable(fill, Gravity.START, ClipDrawable.HORIZONTAL);

        LayerDrawable layers = new LayerDrawable(new Drawable[]{track, clip});
        layers.setId(0, android.R.id.background);
        layers.setId(1, android.R.id.progress);
        pb.setProgressDrawable(layers);
        pb.setMinimumHeight(Math.round(dp(ctx, 8f)));
    }
}
