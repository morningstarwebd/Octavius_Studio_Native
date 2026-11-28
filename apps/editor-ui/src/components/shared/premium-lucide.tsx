"use client";

/**
 * Drop-in barrel for lucide-react with the generic / emoji-feeling glyphs
 * replaced by hand-crafted premium SVG equivalents.
 *
 * Explicit named exports take precedence over the star re-export, so a file
 * only has to change its import source to receive the premium glyph:
 *
 *   import { Sparkles, Plus } from "@/components/shared/premium-lucide";
 *
 * Every non-overridden Lucide icon passes through unchanged.
 */
export * from "lucide-react";

export {
  PremiumSparkles as Sparkles,
  PremiumSparkles as SparklesIcon,
  PremiumWand as Wand2,
  PremiumWand as WandSparkles,
  PremiumWand as WandSparklesIcon,
  PremiumZap as Zap,
  PremiumZap as ZapIcon,
  PremiumStar as Star,
  PremiumStar as StarIcon,
  PremiumActivity as Activity,
  PremiumActivity as ActivityIcon,
  PremiumAlertCircle as AlertCircle,
  PremiumAlertCircle as AlertCircleIcon,
  PremiumAlertCircle as CircleAlert,
  PremiumAlertTriangle as AlertTriangle,
  PremiumAlertTriangle as TriangleAlert,
  PremiumPackage as Package,
  PremiumPackage as PackageIcon,
  PremiumMessageSquare as MessageSquare,
  PremiumMessageSquare as MessageSquareIcon,
  PremiumMessagesSquare as MessagesSquare,
  PremiumMessagesSquare as MessagesSquareIcon,
  PremiumHome as Home,
  PremiumHome as HomeIcon,
  PremiumUser as User,
  PremiumUser as UserIcon,
  PremiumCreditCard as CreditCard,
  PremiumBookOpen as BookOpen,
  PremiumPuzzle as Puzzle,
  PremiumMoon as Moon,
  PremiumMoon as MoonIcon,
  PremiumSun as Sun,
  PremiumSun as SunMedium,
  PremiumSun as SunIcon,
  PremiumDiamond as Diamond,
  PremiumDiamond as DiamondIcon,
  PremiumSearch as Search,
  PremiumSettings as Settings,
  PremiumSettings as Settings2,
  PremiumMoreVertical as MoreVertical,
  PremiumMoreHorizontal as MoreHorizontal,
  PremiumMoreHorizontal as Ellipsis,
  PremiumHelpCircle as HelpCircle,
  PremiumHelpCircle as CircleHelp,
  PremiumLaptop as Laptop,
  PremiumLaptop as LaptopMinimal,
  PremiumCamera as Camera,
  PremiumCamera as CameraIcon,
  PremiumBellRing as BellRing,
  PremiumBellRing as BellRingIcon,
  PremiumBlend as Blend,
} from "./premium-chrome-glyphs";

/* Task-specific intent glyphs — these are additive, not Lucide aliases. */
export {
  ObjectSelectionIcon,
  IntelligentMaskIcon,
  SmoothCurveIcon,
  AutoColorIcon,
  MotionSectionIcon,
  AutoKeyframeIcon,
  ProcessedEffectIcon,
  GenerativeActionIcon,
  BypassIcon,
} from "./premium-task-glyphs";
