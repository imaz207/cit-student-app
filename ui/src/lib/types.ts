// TypeScript mirrors of the JSON emitted by cit-core / cit-ai (camelCase).

export type SectionKey =
  | 'dashboard'
  | 'timetable'
  | 'exams'
  | 'courses'
  | 'transcript'
  | 'plan'
  | 'contact'
  | 'result';

export const SECTION_KEYS: SectionKey[] = [
  'dashboard',
  'timetable',
  'exams',
  'courses',
  'transcript',
  'plan',
  'contact',
  'result',
];

export interface Metric {
  label: string;
  value: string;
}

export interface StrPair {
  label: string;
  value: string;
}

export interface Link {
  text: string;
  href: string;
}

export interface GenericPage {
  title: string;
  excerpt: string;
}

// ------------------------------------------------------------------ dashboard

export interface StudentProfile {
  fullName: string;
  studentId: string;
  department: string;
  term: string;
  photoPath: string | null;
  sequenceNumber: string | null;
  birthDate: string | null;
  phone: string | null;
  email: string | null;
}

export interface DashboardMetrics {
  gpa: number | null;
  lastTermGpa: number | null;
  completedUnits: number | null;
  completedCourses: number | null;
  currentCourses: number | null;
  currentUnits: number | null;
  recordedLectures: number | null;
  absenceHours: number | null;
  absencePercent: number | null;
}

export interface TextPanel {
  title: string;
  text: string;
}

export interface Dashboard {
  profile: StudentProfile;
  metrics: Metric[];
  metricsTyped: DashboardMetrics;
  panels: TextPanel[];
  personal: StrPair[];
  csrf: string | null;
}

// ------------------------------------------------------------------ timetable

export interface TimetableEntry {
  course: string;
  kind: string | null;
  groupRoom: string | null;
  details: string[];
}

export interface TimetableCell {
  startSlot: number;
  span: number;
  entries: TimetableEntry[];
}

export interface TimetableDay {
  day: string;
  cells: TimetableCell[];
}

export interface Timetable {
  term: string;
  studentName: string;
  studentId: string;
  slots: string[];
  days: TimetableDay[];
}

// ---------------------------------------------------------------------- exams

export interface Exam {
  index: number | null;
  dayLabel: string;
  weekday: string | null;
  date: string | null;
  courseCode: string;
  courseName: string;
}

export interface ExamSchedule {
  term: string;
  studentName: string;
  studentId: string;
  scheduledCount: number | null;
  exams: Exam[];
  warnings: string[];
  unpublished: boolean;
  message: string | null;
}

// -------------------------------------------------------------------- courses

export type AttendanceStatus = 'present' | 'absent' | 'other';

export interface AttendanceStat {
  label: string;
  percentText: string;
  percent: number | null;
  registeredHours: number | null;
  present: number | null;
  absent: number | null;
  unrecorded: number | null;
  details: string[];
}

export interface Lecture {
  index: number;
  title: string;
  date: string;
  kind: string;
  hours: number | null;
  hoursText: string;
  notes: string;
  attendanceText: string;
  attendance: AttendanceStatus;
}

export interface CourseworkItem {
  index: number;
  title: string;
  kind: string;
  maxScore: number | null;
  earnedScore: number | null;
  maxText: string;
  earnedText: string;
}

export interface CourseworkTotal {
  maxScore: number | null;
  earnedScore: number | null;
  maxText: string;
  earnedText: string;
}

export interface Course {
  key: string;
  code: string;
  name: string;
  units: number | null;
  unitsText: string;
  theoryGroup: string | null;
  practicalGroup: string | null;
  attendanceStats: AttendanceStat[];
  lectures: Lecture[];
  coursework: CourseworkItem[];
  courseworkTotal: CourseworkTotal | null;
}

export interface CoursesPage {
  term: string;
  summary: Metric[];
  courses: Course[];
}

// ----------------------------------------------------------------- transcript

export interface TranscriptSummary {
  pairs: StrPair[];
  registeredCourses: number | null;
  completedCourses: number | null;
  registeredUnits: number | null;
  completedUnits: number | null;
  finalGpa: number | null;
  finalGpaText: string;
}

export interface TranscriptCourse {
  index: number;
  code: string;
  name: string;
  unitsText: string;
  units: number | null;
  grade: string;
  gradeValue: number | null;
  pointsText: string;
  points: number | null;
}

export interface TranscriptTerm {
  name: string;
  courses: TranscriptCourse[];
  note: string | null;
}

export interface Transcript {
  studentName: string;
  studentId: string;
  major: string;
  summary: TranscriptSummary;
  terms: TranscriptTerm[];
}

// ------------------------------------------------------------------------ plan

export interface PlanItem {
  index: number;
  code: string;
  name: string;
  completion: string;
  availability: string;
  state: string | null;
  links: Link[];
}

export interface RequiredPlan {
  stats: Metric[];
  completionPercent: number | null;
  completionText: string;
  remainingText: string;
  identity: StrPair[];
  items: PlanItem[];
  empty: boolean;
  emptyMessage: string | null;
}

// --------------------------------------------------------------------- contact

export interface ContactMessage {
  from: string;
  author: string | null;
  body: string;
  meta: string[];
}

export interface ContactPage {
  messageCount: number | null;
  studentName: string | null;
  studentId: string | null;
  department: string | null;
  messages: ContactMessage[];
}

// ------------------------------------------------------------------ cached/acct

export interface AccountRecord {
  accountId: string;
  studentId: string;
  displayName: string;
  department: string | null;
  term: string | null;
  createdAt: number;
  lastUsedAt: number;
}

export type SectionStatusValue = 'fresh' | 'blocked' | 'unavailable' | 'failed';

export interface SectionStatusRecord {
  section: string;
  status: SectionStatusValue;
  message: string | null;
  updatedAt: number;
}

export interface SnapshotMeta {
  section: string;
  fetchedAt: number;
  schemaVersion: number;
}

export interface CachedData {
  account: AccountRecord | null;
  dashboard: Dashboard | null;
  timetable: Timetable | null;
  exams: ExamSchedule | null;
  courses: CoursesPage | null;
  transcript: Transcript | null;
  plan: RequiredPlan | null;
  contact: ContactPage | null;
  result: GenericPage | null;
  statuses: SectionStatusRecord[];
  snapshots: SnapshotMeta[];
  photoDataUrl: string | null;
  lastSyncedAt: number | null;
}

// ----------------------------------------------------------------------- sync

export type SectionOutcome =
  | { kind: 'fresh'; changed: boolean; fetchedAt: number }
  | { kind: 'blocked'; message: string }
  | { kind: 'unavailable'; message: string }
  | { kind: 'failed'; code: string; message: string };

export interface ErrorInfo {
  code: string;
  message: string;
}

export interface SectionResult {
  section: string;
  outcome: SectionOutcome;
}

export interface SyncReport {
  accountId: string;
  startedAt: number;
  finishedAt: number;
  results: SectionResult[];
  reauthenticated: boolean;
  error: ErrorInfo | null;
}

export type SyncEvent =
  | { type: 'sectionStarted'; section: string }
  | { type: 'sectionFinished'; section: string; outcome: SectionOutcome }
  | { type: 'reauthenticated' }
  | { type: 'finished'; report: SyncReport };

export interface BootstrapInfo {
  accountId: string | null;
  cached: CachedData | null;
}

export interface LoginResult {
  report: SyncReport;
  cached: CachedData;
}

// ------------------------------------------------------------------- update

export interface UpdateInfo {
  available: boolean;
  currentVersion: string;
  latestVersion: string;
  url: string;
}

// ------------------------------------------------------------------------- ai

export type ToolMode = 'auto' | 'on' | 'off';

export interface AiSettings {
  providerId: string;
  baseUrl: string;
  model: string;
  toolMode: ToolMode;
  includeContact: boolean;
  redactPersonal: boolean;
  customInstructions: string;
  models: string[];
  supportsTools: boolean | null;
}

export interface ProviderPreset {
  id: string;
  labelAr: string;
  descriptionAr: string;
  defaultBaseUrl: string;
  defaultModel: string;
  needsBaseUrl: boolean;
  keyPlaceholder: string;
}

export interface AssistantStateInfo {
  settings: AiSettings;
  hasApiKey: boolean;
  presets: ProviderPreset[];
}

export interface ConnectionCheck {
  ok: boolean;
  models: string[];
  modelsEndpoint: boolean;
  message: string;
}

export interface Conversation {
  id: string;
  accountId: string;
  title: string;
  createdAt: number;
  updatedAt: number;
}

export interface ChatMessage {
  id: string;
  conversationId: string;
  role: 'user' | 'assistant' | 'tool' | string;
  content: string;
  name: string | null;
  toolCallId: string | null;
  metaJson: string | null;
  createdAt: number;
}

export type AiEvent =
  | { type: 'conversationCreated'; conversationId: string; title: string }
  | { type: 'textDelta'; delta: string }
  | { type: 'toolCallStarted'; id: string; name: string; label: string }
  | { type: 'toolCallFinished'; id: string; name: string; ok: boolean; summary: string }
  | {
      type: 'done';
      conversationId: string;
      messageId: string;
      content: string;
      fallback: boolean;
      toolRounds: number;
    }
  | { type: 'cancelled'; conversationId: string; messageId: string | null; partial: string }
  | { type: 'error'; code: string; message: string };

export interface TurnEvent {
  turnId: string;
  event: AiEvent;
}

export interface NavigateEvent {
  screen: string;
  params: Record<string, unknown>;
}

export interface AppErrorShape {
  code: string;
  message: string;
}

export interface PdfResult {
  path: string;
  fileName: string;
  section: string;
}
