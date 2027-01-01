// AUTO-GENERATED development mock backend (sanitized sample data).
// Loaded only in dev mode when the URL contains ?mock=1. Never bundled in
// production builds (see api.ts / AppStore.init).
import type {
  AbsenceLevel,
  AbsenceReport,
  AbsenceStat,
  AccountRecord,
  AiSettings,
  Announcement,
  AnnouncementCache,
  AssistantStateInfo,
  CachedData,
  CalendarExportResult,
  ChatMessage,
  ConnectionCheck,
  Conversation,
  CourseAbsence,
  GpaOverview,
  GpaSelection,
  GpaSimulation,
  ProviderPreset,
  RemindersSettings,
  SecurityStatus,
  StudySettings,
  TodayBriefing,
} from './types';
import type { Screen } from './stores/app.svelte';

export const MOCK_CACHED: CachedData = {"account":{"accountId":"acc_0000000000000000","studentId":"999999999","displayName":"طالب تجريبي","department":"القسم العام","term":"خريف 2027/26","createdAt":1798470000,"lastUsedAt":1798480000},"contact":{"department":"القسم العام","messageCount":0,"messages":[],"studentId":"999999999","studentName":"طالب تجريبي"},"courses":{"courses":[{"attendanceStats":[{"absent":16,"details":["الساعات المسجلة: 54","الحضور: 38 | الغياب: 16","غير مرصودة: 0"],"label":"غياب النظري","percent":29.63,"percentText":"29.63%","present":38,"registeredHours":54,"unrecorded":0},{"absent":0,"details":["الساعات المسجلة: 0","الحضور: 0 | الغياب: 0","غير مرصودة: 0"],"label":"غياب العملي","percent":null,"percentText":"—","present":0,"registeredHours":0,"unrecorded":0}],"code":"م.ع 101","coursework":[{"earnedScore":11,"earnedText":"11","index":1,"kind":"نظري","maxScore":15,"maxText":"15","title":"امتحان جزئي أول"},{"earnedScore":7,"earnedText":"7","index":2,"kind":"نظري","maxScore":15,"maxText":"15","title":"امتحان جزئي ثاني"},{"earnedScore":10,"earnedText":"10","index":3,"kind":"نظري","maxScore":10,"maxText":"10","title":"حضور ومشاركة"}],"courseworkTotal":{"earnedScore":28,"earnedText":"28","maxScore":40,"maxText":"40"},"key":"100240","lectures":[{"attendance":"present","attendanceText":"حاضر","date":"2026-09-27","hours":2,"hoursText":"2","index":1,"kind":"نظري","notes":"","title":"الدوال: تعريف وتصنيف الدوال - الدوال الزوجية والفردية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-09-29","hours":2,"hoursText":"2","index":2,"kind":"نظري","notes":"","title":"نطاق ومدى الدالة"},{"attendance":"absent","attendanceText":"غائب","date":"2026-10-04","hours":2,"hoursText":"2","index":3,"kind":"نظري","notes":"","title":"الدوال التركيبية والدوال العكسية"},{"attendance":"absent","attendanceText":"غائب","date":"2026-10-06","hours":2,"hoursText":"2","index":4,"kind":"نظري","notes":"","title":"النهايات: تعريف النهاية وطرق حسابها"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-11","hours":2,"hoursText":"2","index":5,"kind":"نظري","notes":"","title":"طريقة الضرب في المرافق والنهاية عند المالانهاية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-13","hours":2,"hoursText":"2","index":6,"kind":"نظري","notes":"","title":"النهاية من جانب واحد والاتصال"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-18","hours":2,"hoursText":"2","index":7,"kind":"نظري","notes":"","title":"قواعد إيجاد المشتقات"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-20","hours":2,"hoursText":"2","index":8,"kind":"نظري","notes":"","title":"مشتقة الدوال المثلثية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-25","hours":2,"hoursText":"2","index":9,"kind":"نظري","notes":"","title":"تفاضل الدوال اللوغارثمية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-27","hours":2,"hoursText":"2","index":10,"kind":"نظري","notes":"","title":"مشتقة الدوال الأسية والزائدية"},{"attendance":"absent","attendanceText":"غائب","date":"2026-11-01","hours":2,"hoursText":"2","index":11,"kind":"نظري","notes":"","title":"الاشتقاق اللوغارثمي"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-03","hours":2,"hoursText":"2","index":12,"kind":"نظري","notes":"","title":"مشتقة الدوال المثلثية العكسية والزائدية العكسية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-08","hours":2,"hoursText":"2","index":13,"kind":"نظري","notes":"","title":"مراجعة عامة"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-10","hours":2,"hoursText":"2","index":14,"kind":"نظري","notes":"","title":"التكامل"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-15","hours":2,"hoursText":"2","index":15,"kind":"نظري","notes":"","title":"تكامل الدوال المثلثية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-17","hours":2,"hoursText":"2","index":16,"kind":"نظري","notes":"","title":"تكامل القوس (قاعدة القوى للتكامل ) والتكامل باستخدام اللوغاريثم الطبيعي"},{"attendance":"absent","attendanceText":"غائب","date":"2026-11-22","hours":2,"hoursText":"2","index":17,"kind":"نظري","notes":"","title":"التكامل بالتعويض"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-24","hours":2,"hoursText":"2","index":18,"kind":"نظري","notes":"","title":"التكامل بالتجزيء (مقدمة)"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-29","hours":2,"hoursText":"2","index":19,"kind":"نظري","notes":"","title":"التكامل بالتجزيء (2)"},{"attendance":"absent","attendanceText":"غائب","date":"2026-12-01","hours":2,"hoursText":"2","index":20,"kind":"نظري","notes":"","title":"التكاملات المثلثية"},{"attendance":"absent","attendanceText":"غائب","date":"2026-12-06","hours":2,"hoursText":"2","index":21,"kind":"نظري","notes":"","title":"التكاملات القياسية (طريقة القسمة المطولة)"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-08","hours":2,"hoursText":"2","index":22,"kind":"نظري","notes":"","title":"الكسور الجزئية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-13","hours":2,"hoursText":"2","index":23,"kind":"نظري","notes":"يوم الامتحان الجزئي الثاني","title":"مراجعة عامة"},{"attendance":"absent","attendanceText":"غائب","date":"2026-12-15","hours":2,"hoursText":"2","index":24,"kind":"نظري","notes":"","title":"تطبيقات المشتقات: معادلة المماس والعمودي عليه"},{"attendance":"absent","attendanceText":"غائب","date":"2026-12-20","hours":2,"hoursText":"2","index":25,"kind":"نظري","notes":"","title":"اختبارات المشتقات ورسم بيان الدوال"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-22","hours":2,"hoursText":"2","index":26,"kind":"نظري","notes":"","title":"تطبيقات على التكامل: المساحات"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-27","hours":2,"hoursText":"2","index":27,"kind":"نظري","notes":"","title":"حساب المساحة بين المنحنيات"}],"name":"رياضة I","practicalGroup":null,"theoryGroup":"1","units":3,"unitsText":"3 وحدات"},{"attendanceStats":[{"absent":10,"details":["الساعات المسجلة: 24","الحضور: 14 | الغياب: 10","غير مرصودة: 0"],"label":"غياب النظري","percent":41.67,"percentText":"41.67%","present":14,"registeredHours":24,"unrecorded":0},{"absent":6,"details":["الساعات المسجلة: 24","الحضور: 18 | الغياب: 6","غير مرصودة: 0"],"label":"غياب العملي","percent":25,"percentText":"25%","present":18,"registeredHours":24,"unrecorded":0}],"code":"م.ع 102","coursework":[{"earnedScore":10,"earnedText":"10","index":1,"kind":"نظري","maxScore":10,"maxText":"10","title":"امتحان جزئي أول"},{"earnedScore":7,"earnedText":"7","index":2,"kind":"نظري","maxScore":10,"maxText":"10","title":"امتحان جزئي ثاني"},{"earnedScore":1,"earnedText":"1","index":3,"kind":"نظري","maxScore":3,"maxText":"3","title":"حضور ومشاركة"},{"earnedScore":2,"earnedText":"2","index":4,"kind":"نظري","maxScore":2,"maxText":"2","title":"واجبات"},{"earnedScore":10,"earnedText":"10","index":5,"kind":"عملي","maxScore":10,"maxText":"10","title":"امتحان جزئي عملي"},{"earnedScore":2,"earnedText":"2","index":6,"kind":"عملي","maxScore":2,"maxText":"2","title":"واجبات"},{"earnedScore":2,"earnedText":"2","index":7,"kind":"عملي","maxScore":3,"maxText":"3","title":"حضور ومشاركة"}],"courseworkTotal":{"earnedScore":34,"earnedText":"34","maxScore":40,"maxText":"40"},"key":"100241","lectures":[{"attendance":"absent","attendanceText":"غائب","date":"2026-09-30","hours":2,"hoursText":"2","index":1,"kind":"نظري","notes":"","title":"الخوارزميات و المخططات الانسيابية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-07","hours":2,"hoursText":"2","index":2,"kind":"نظري","notes":"","title":"أساسيات البرمجة"},{"attendance":"absent","attendanceText":"غائب","date":"2026-10-14","hours":2,"hoursText":"2","index":3,"kind":"نظري","notes":"","title":"Cin ,Cout,Variables"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-21","hours":2,"hoursText":"2","index":4,"kind":"نظري","notes":"","title":"التراكيب الشرطية if else"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-28","hours":2,"hoursText":"2","index":5,"kind":"نظري","notes":"","title":"التركيب ااشرطي switch"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-04","hours":2,"hoursText":"2","index":6,"kind":"نظري","notes":"","title":"الحلقات التكرارية حلقـــــــــــة for"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-11","hours":2,"hoursText":"2","index":7,"kind":"نظري","notes":"","title":"الحلقات التكرارية حلقـــــــــــتا while , do while"},{"attendance":"absent","attendanceText":"غائب","date":"2026-11-25","hours":2,"hoursText":"2","index":8,"kind":"نظري","notes":"","title":"break وcontinue وتطبيقات على الحلقات"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-01","hours":2,"hoursText":"2","index":9,"kind":"نظري","notes":"محاضرة تعويضية","title":"المصفوفات (Arrays) المصفوفات أحادية البعد"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-02","hours":2,"hoursText":"2","index":10,"kind":"نظري","notes":"","title":"المصفوفات ثنائية البعد"},{"attendance":"absent","attendanceText":"غائب","date":"2026-12-09","hours":2,"hoursText":"2","index":11,"kind":"نظري","notes":"","title":"مراجعة للمصفوفات"},{"attendance":"absent","attendanceText":"غائب","date":"2026-12-23","hours":2,"hoursText":"2","index":12,"kind":"نظري","notes":"","title":"حل التماري"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-05","hours":2,"hoursText":"2","index":13,"kind":"عملي","notes":"","title":"تعريف لبيئة codebloks"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-12","hours":2,"hoursText":"2","index":14,"kind":"عملي","notes":"","title":"المتغيرات و التعامل مع الاخطاء"},{"attendance":"absent","attendanceText":"غائب","date":"2026-10-19","hours":2,"hoursText":"2","index":15,"kind":"عملي","notes":"","title":"الإدخال والعمليات الحسابية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-26","hours":2,"hoursText":"2","index":16,"kind":"عملي","notes":"","title":"التراكيب الشرطية والعوامل المنطقية و العلائقية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-02","hours":2,"hoursText":"2","index":17,"kind":"عملي","notes":"","title":"عبارة switch"},{"attendance":"absent","attendanceText":"غائب","date":"2026-11-09","hours":2,"hoursText":"2","index":18,"kind":"عملي","notes":"","title":"الحلقات التكرارية حلقـــــــــــة for"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-16","hours":2,"hoursText":"2","index":19,"kind":"عملي","notes":"","title":"الحلقات التكرارية حلقـــــــــــتا while , do while"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-23","hours":2,"hoursText":"2","index":20,"kind":"عملي","notes":"","title":"break وcontinue وتطبيقات على الحلقات"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-30","hours":2,"hoursText":"2","index":21,"kind":"عملي","notes":"","title":"الامتحان النصفي العملي"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-07","hours":2,"hoursText":"2","index":22,"kind":"عملي","notes":"","title":"مراجة للحلقات و switch"},{"attendance":"absent","attendanceText":"غائب","date":"2026-12-14","hours":2,"hoursText":"2","index":23,"kind":"عملي","notes":"","title":"المصفوفات (Arrays) المصفوفات أحادية البعد"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-21","hours":2,"hoursText":"2","index":24,"kind":"عملي","notes":"","title":"المصفوفات (Arrays) المصفوفات ثنائية البعد"}],"name":"حاسوب I","practicalGroup":"1","theoryGroup":"4","units":3,"unitsText":"3 وحدات"},{"attendanceStats":[{"absent":14,"details":["الساعات المسجلة: 52","الحضور: 38 | الغياب: 14","غير مرصودة: 0"],"label":"غياب النظري","percent":26.92,"percentText":"26.92%","present":38,"registeredHours":52,"unrecorded":0},{"absent":0,"details":["الساعات المسجلة: 0","الحضور: 0 | الغياب: 0","غير مرصودة: 0"],"label":"غياب العملي","percent":null,"percentText":"—","present":0,"registeredHours":0,"unrecorded":0}],"code":"م.ع 103","coursework":[{"earnedScore":11.5,"earnedText":"11.5","index":1,"kind":"نظري","maxScore":15,"maxText":"15","title":"امتحان جزئي أول"},{"earnedScore":12.5,"earnedText":"12.5","index":2,"kind":"نظري","maxScore":15,"maxText":"15","title":"امتحان جزئي ثاني"},{"earnedScore":7,"earnedText":"7","index":3,"kind":"نظري","maxScore":7,"maxText":"7","title":"حضور ومشاركة"},{"earnedScore":2,"earnedText":"2","index":4,"kind":"نظري","maxScore":3,"maxText":"3","title":"واجبات"}],"courseworkTotal":{"earnedScore":33,"earnedText":"33","maxScore":40,"maxText":"40"},"key":"100242","lectures":[{"attendance":"present","attendanceText":"حاضر","date":"2026-09-27","hours":2,"hoursText":"2","index":1,"kind":"نظري","notes":"Simple present ( verb to be )","title":"Check up"},{"attendance":"absent","attendanceText":"غائب","date":"2026-09-30","hours":2,"hoursText":"2","index":2,"kind":"نظري","notes":"Letters and numbers","title":"Check up"},{"attendance":"absent","attendanceText":"غائب","date":"2026-10-04","hours":2,"hoursText":"2","index":3,"kind":"نظري","notes":"Dates and times","title":"Check up"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-07","hours":2,"hoursText":"2","index":4,"kind":"نظري","notes":"Naming","title":"Parts 1"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-11","hours":2,"hoursText":"2","index":5,"kind":"نظري","notes":"Assembling","title":"Parts 1"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-14","hours":2,"hoursText":"2","index":6,"kind":"نظري","notes":"Ordering","title":"Parts 1"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-18","hours":2,"hoursText":"2","index":7,"kind":"نظري","notes":"","title":"Review Unit A"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-21","hours":2,"hoursText":"2","index":8,"kind":"نظري","notes":"tools 1","title":"Parts 2"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-27","hours":2,"hoursText":"2","index":9,"kind":"نظري","notes":"Tools 2 تعويضية","title":"Parts 2"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-28","hours":2,"hoursText":"2","index":10,"kind":"نظري","notes":"Functions 1","title":"Parts 2"},{"attendance":"absent","attendanceText":"غائب","date":"2026-11-01","hours":2,"hoursText":"2","index":11,"kind":"نظري","notes":"Functions 2","title":"Parts 2"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-04","hours":2,"hoursText":"2","index":12,"kind":"نظري","notes":"Locations 1","title":"Parts 2"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-08","hours":2,"hoursText":"2","index":13,"kind":"نظري","notes":"Location 2","title":"Parts 2"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-11","hours":2,"hoursText":"2","index":14,"kind":"نظري","notes":"Direction 1","title":"Movement"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-15","hours":2,"hoursText":"2","index":15,"kind":"نظري","notes":"Directions 2","title":"Movement"},{"attendance":"absent","attendanceText":"غائب","date":"2026-11-18","hours":2,"hoursText":"2","index":16,"kind":"نظري","notes":"Instructions 1","title":"Movement"},{"attendance":"absent","attendanceText":"غائب","date":"2026-11-22","hours":2,"hoursText":"2","index":17,"kind":"نظري","notes":"Instructions 2","title":"Movement"},{"attendance":"absent","attendanceText":"غائب","date":"2026-11-25","hours":2,"hoursText":"2","index":18,"kind":"نظري","notes":"Imperative + present simple","title":"Movement"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-29","hours":2,"hoursText":"2","index":19,"kind":"نظري","notes":"Actions _ Using an instruction manual","title":"Movement"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-02","hours":2,"hoursText":"2","index":20,"kind":"نظري","notes":"Actions 2_ when clause","title":"Movement"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-06","hours":2,"hoursText":"2","index":21,"kind":"نظري","notes":"","title":"Review Unit B"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-09","hours":2,"hoursText":"2","index":22,"kind":"نظري","notes":"","title":"Review Unit B_2"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-13","hours":2,"hoursText":"2","index":23,"kind":"نظري","notes":"Heating system 1","title":"Flow"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-16","hours":2,"hoursText":"2","index":24,"kind":"نظري","notes":"Flow 2","title":"Flow"},{"attendance":"absent","attendanceText":"غائب","date":"2026-12-20","hours":2,"hoursText":"2","index":25,"kind":"نظري","notes":"Electrical circuit 1","title":"Flow"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-23","hours":2,"hoursText":"2","index":26,"kind":"نظري","notes":"Electric circuit","title":"Flow"}],"name":"مصطلحات فنية I","practicalGroup":null,"theoryGroup":"1","units":3,"unitsText":"3 وحدات"},{"attendanceStats":[{"absent":15,"details":["الساعات المسجلة: 42","الحضور: 27 | الغياب: 15","غير مرصودة: 0"],"label":"غياب النظري","percent":35.71,"percentText":"35.71%","present":27,"registeredHours":42,"unrecorded":0},{"absent":0,"details":["الساعات المسجلة: 18","الحضور: 4 | الغياب: 0","غير مرصودة: 14"],"label":"غياب العملي","percent":0,"percentText":"0%","present":4,"registeredHours":18,"unrecorded":14}],"code":"م.ع 104","coursework":[{"earnedScore":3,"earnedText":"3","index":1,"kind":"نظري","maxScore":10,"maxText":"10","title":"امتحان جزئي أول"},{"earnedScore":2,"earnedText":"2","index":2,"kind":"نظري","maxScore":10,"maxText":"10","title":"امتحان جزئي ثاني"},{"earnedScore":16,"earnedText":"16","index":3,"kind":"نظري","maxScore":20,"maxText":"20","title":"حضور ومشاركة"}],"courseworkTotal":{"earnedScore":21,"earnedText":"21","maxScore":40,"maxText":"40"},"key":"100243","lectures":[{"attendance":"absent","attendanceText":"غائب","date":"2026-09-26","hours":3,"hoursText":"3","index":1,"kind":"نظري","notes":"","title":"تعريف بالمادة ومفردات المقرر + نظام التقييم + مراجعة أساسيات الرياضيات"},{"attendance":"absent","attendanceText":"غائب","date":"2026-10-03","hours":3,"hoursText":"3","index":2,"kind":"نظري","notes":"","title":"وحدات القياس وتطبيقاتها + المتجهات + مقدمة في الحركة الخطية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-10","hours":3,"hoursText":"3","index":3,"kind":"نظري","notes":"","title":"الحركة في خط مستقيم"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-17","hours":3,"hoursText":"3","index":4,"kind":"نظري","notes":"","title":"المقذوفات"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-24","hours":3,"hoursText":"3","index":5,"kind":"نظري","notes":"","title":"الحركة الدائرية والدورانية"},{"attendance":"present","attendanceText":"حاضر","date":"2026-10-31","hours":3,"hoursText":"3","index":6,"kind":"نظري","notes":"","title":"قوانين نيوتن + مراجعة للامتحان الجزئي الأول"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-07","hours":3,"hoursText":"3","index":7,"kind":"نظري","notes":"","title":"قوانين نيوتن + الطاقة والشغل"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-14","hours":3,"hoursText":"3","index":8,"kind":"نظري","notes":"","title":"الطاقة والشغل والقدرة"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-21","hours":3,"hoursText":"3","index":9,"kind":"نظري","notes":"","title":"الطاقة والشغل والقدرة + العزم والازدواج"},{"attendance":"present","attendanceText":"حاضر","date":"2026-11-28","hours":3,"hoursText":"3","index":10,"kind":"نظري","notes":"","title":"العزم، ازدواج القوى، مركز الكتلة، عزم القصور الذاتي"},{"attendance":"absent","attendanceText":"غائب","date":"2026-12-05","hours":3,"hoursText":"3","index":11,"kind":"نظري","notes":"","title":"الدفع + كمية الحركة + التصادم"},{"attendance":"absent","attendanceText":"غائب","date":"2026-12-12","hours":3,"hoursText":"3","index":12,"kind":"نظري","notes":"","title":"درجة الحرارة + التمدد الحراري + كمية الحرارة"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-19","hours":3,"hoursText":"3","index":13,"kind":"نظري","notes":"","title":"الاهتزازات، الموجات الصوتية، تأثير دوبلر"},{"attendance":"absent","attendanceText":"غائب","date":"2026-12-26","hours":3,"hoursText":"3","index":14,"kind":"نظري","notes":"","title":"مراجعة للامتحان النهائي وختام المقرر"},{"attendance":"other","attendanceText":"غير مرصود","date":"2026-10-01","hours":1,"hoursText":"1","index":15,"kind":"عملي","notes":"","title":"التعرف على المعمل"},{"attendance":"other","attendanceText":"غير مرصود","date":"2026-10-08","hours":2,"hoursText":"2","index":16,"kind":"عملي","notes":"","title":"قياس عجلة الجاذبيه لارضيه باستخدام البندول البسيط"},{"attendance":"other","attendanceText":"غير مرصود","date":"2026-10-15","hours":1,"hoursText":"1","index":17,"kind":"عملي","notes":"","title":"دراسة العلاقه بين القوة والتمدد بقانون هوك"},{"attendance":"other","attendanceText":"غير مرصود","date":"2026-10-22","hours":2,"hoursText":"2","index":18,"kind":"عملي","notes":"","title":"حركة المقذوفات بالمعمل الافتراضي"},{"attendance":"other","attendanceText":"غير مرصود","date":"2026-10-29","hours":2,"hoursText":"2","index":19,"kind":"عملي","notes":"","title":"القياس بالقدمه ذات الورنيه"},{"attendance":"other","attendanceText":"غير مرصود","date":"2026-11-05","hours":2,"hoursText":"2","index":20,"kind":"عملي","notes":"","title":"القياس بجهاز الميكرو ميتر"},{"attendance":"other","attendanceText":"غير مرصود","date":"2026-11-12","hours":2,"hoursText":"2","index":21,"kind":"عملي","notes":"","title":"تحقيق قوانين نيوتن للحركه"},{"attendance":"other","attendanceText":"غير مرصود","date":"2026-11-26","hours":2,"hoursText":"2","index":22,"kind":"عملي","notes":"","title":"ايجاد سرعة الصوت معمليا"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-03","hours":2,"hoursText":"2","index":23,"kind":"عملي","notes":"","title":"مراجعه"},{"attendance":"present","attendanceText":"حاضر","date":"2026-12-10","hours":2,"hoursText":"2","index":24,"kind":"عملي","notes":"","title":"مراجعه"}],"name":"فيزياء I","practicalGroup":"2","theoryGroup":"3","units":3,"unitsText":"3 وحدات"}],"summary":[{"label":"المقررات المسجلة","value":"4"},{"label":"الوحدات المسجلة","value":"12"},{"label":"المحاضرات المسجلة","value":"101"},{"label":"أعمال الفصل","value":"17"}],"term":"خريف 2027/26"},"dashboard":{"csrf":null,"metrics":[{"label":"المعدل التراكمي","value":"7.25%"},{"label":"آخر معدل فصلي","value":"7.25%"},{"label":"الوحدات المنجزة","value":"0"},{"label":"المقررات المنجزة","value":"0"},{"label":"مقررات الفصل الحالي","value":"4"},{"label":"وحدات الفصل الحالي","value":"12"},{"label":"المحاضرات المسجلة","value":"101"},{"label":"ساعات الغياب","value":"61"},{"label":"نسبة الغياب","value":"30.5%"}],"metricsTyped":{"absenceHours":61,"absencePercent":30.5,"completedCourses":0,"completedUnits":0,"currentCourses":4,"currentUnits":12,"gpa":7.25,"lastTermGpa":7.25,"recordedLectures":101},"panels":[{"text":"0%المنجزة: 0 من 21المتاحة للتنزيل: 10 | غير المتاحة: 11","title":"إنجاز الخطة الدراسية"},{"text":"خريف 2026/25 — فصلي: 7.75% | تراكمي: 7.75%ربيع 2026/25 — فصلي: 7.25% | تراكمي: 7.25%","title":"تطور المعدل عبر الفصول"}],"personal":[{"label":"رقم القيد","value":"999999999"},{"label":"رقم التسلسل","value":"1001"},{"label":"القسم العلمي","value":"القسم العام"},{"label":"تاريخ الميلاد","value":"2001-01-01"}],"profile":{"birthDate":"2001-01-01","department":"القسم العام","email":null,"fullName":"طالب تجريبي","phone":null,"photoPath":null,"sequenceNumber":"1001","studentId":"999999999","term":"خريف 2027/26"}},"exams":{"exams":[{"courseCode":"م.ع 101","courseName":"رياضـة I","date":"02/01/2027","dayLabel":"اليوم 1","index":1,"weekday":"السبت"},{"courseCode":"م.ع 102","courseName":"حاسوب I","date":"04/01/2027","dayLabel":"اليوم 3","index":2,"weekday":"الاثنين"},{"courseCode":"م.ع 104","courseName":"فيزياء I","date":"10/01/2027","dayLabel":"اليوم 8","index":3,"weekday":"الأحد"},{"courseCode":"م.ع 103","courseName":"مصطلحات فنية I","date":"12/01/2027","dayLabel":"اليوم 10","index":4,"weekday":"الثلاثاء"}],"message":null,"scheduledCount":4,"studentId":"999999999","studentName":"طالب تجريبي","term":"خريف 2027/26","unpublished":false,"warnings":[]},"lastSyncedAt":1798480000,"photoDataUrl":"data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIxNjAiIGhlaWdodD0iMTYwIj48ZGVmcz48bGluZWFyR3JhZGllbnQgaWQ9ImciIHgxPSIwIiB5MT0iMCIgeDI9IjEiIHkyPSIxIj48c3RvcCBvZmZzZXQ9IjAiIHN0b3AtY29sb3I9IiNmYjkyM2MiLz48c3RvcCBvZmZzZXQ9IjEiIHN0b3AtY29sb3I9IiNkOTUyMGEiLz48L2xpbmVhckdyYWRpZW50PjwvZGVmcz48cmVjdCB3aWR0aD0iMTYwIiBoZWlnaHQ9IjE2MCIgZmlsbD0idXJsKCNnKSIvPjxjaXJjbGUgY3g9IjgwIiBjeT0iNjIiIHI9IjMwIiBmaWxsPSJyZ2JhKDI1NSwyNTUsMjU1LC45MikiLz48cGF0aCBkPSJNMjYgMTYwYzQtMzQgMjYtNTIgNTQtNTJzNTAgMTggNTQgNTJ6IiBmaWxsPSJyZ2JhKDI1NSwyNTUsMjU1LC45MikiLz48L3N2Zz4=","plan":{"completionPercent":0,"completionText":"نسبة إنجاز الخطة الدراسية: 0%","empty":false,"emptyMessage":null,"identity":[{"label":"اسم الطالب","value":"طالب تجريبي"},{"label":"رقم القيد","value":"999999999"},{"label":"القسم / الشعبة","value":"القسم العام"}],"items":[{"availability":"متاح","code":"م.ع 101","completion":"غير منجز","index":1,"links":[],"name":"رياضـة I","state":"open"},{"availability":"متاح","code":"م.ع 102","completion":"غير منجز","index":2,"links":[],"name":"حاسوب I","state":"open"},{"availability":"متاح","code":"م.ع 103","completion":"غير منجز","index":3,"links":[],"name":"مصطلحات فنية I","state":"open"},{"availability":"متاح","code":"م.ع 104","completion":"غير منجز","index":4,"links":[],"name":"فيزياء I","state":"open"},{"availability":"متاح","code":"م.ع 105","completion":"غير منجز","index":5,"links":[],"name":"رسم هندسي","state":"open"},{"availability":"متاح","code":"م.ع 107","completion":"غير منجز","index":6,"links":[],"name":"لغة عربية","state":"open"},{"availability":"*-رياضـة I","code":"م.ع 201","completion":"غير منجز","index":7,"links":[],"name":"رياضـة II","state":"pending"},{"availability":"*-حاسوب I","code":"م.ع 202","completion":"غير منجز","index":8,"links":[],"name":"حاسوب II","state":"pending"},{"availability":"*-مصطلحات فنية I","code":"م.ع 203","completion":"غير منجز","index":9,"links":[],"name":"مصطلحات فنية II","state":"pending"},{"availability":"*-فيزياء I","code":"م.ع 204","completion":"غير منجز","index":10,"links":[],"name":"فيزياء II","state":"pending"},{"availability":"*-رياضـة I","code":"م.ع 205","completion":"غير منجز","index":11,"links":[],"name":"استاتيكا","state":"pending"},{"availability":"متاح","code":"م.ع 206","completion":"غير منجز","index":12,"links":[],"name":"تقنية الورش","state":"open"},{"availability":"*-رياضـة I","code":"م.ع 301","completion":"غير منجز","index":13,"links":[],"name":"جبر خطي","state":"pending"},{"availability":"*-رياضـة I","code":"م.ع 302","completion":"غير منجز","index":14,"links":[],"name":"إحصاء واحتمالات","state":"pending"},{"availability":"متاح","code":"م.ع 303","completion":"غير منجز","index":15,"links":[],"name":"كيمياء","state":"open"},{"availability":"*-رياضـة II-استاتيكا","code":"م.ع 304","completion":"غير منجز","index":16,"links":[],"name":"رياضة هندسية","state":"pending"},{"availability":"*-فيزياء I","code":"م.ع 305","completion":"غير منجز","index":17,"links":[],"name":"خواص مواد","state":"pending"},{"availability":"*-حاسوب II-جبر خطي","code":"م.ع 401","completion":"غير منجز","index":18,"links":[],"name":"تحليل عددي","state":"pending"},{"availability":"متاح","code":"م.ع 402","completion":"غير منجز","index":19,"links":[],"name":"علوم إسلامية","state":"open"},{"availability":"*-لغة عربية","code":"م.ع 601","completion":"غير منجز","index":20,"links":[],"name":"كتابة تقارير فنية","state":"pending"},{"availability":"متاح","code":"م.ع 602","completion":"غير منجز","index":21,"links":[],"name":"طرق بحث","state":"open"}],"remainingText":"المقررات المتبقية: 21","stats":[{"label":"إجمالي المقررات المطلوبة","value":"21"},{"label":"المقررات المنجزة","value":"0"},{"label":"المقررات المتاحة للتنزيل","value":"10"},{"label":"المقررات غير المتاحة","value":"11"}]},"result":null,"snapshots":[{"fetchedAt":1798485779,"schemaVersion":1,"section":"dashboard"},{"fetchedAt":1798485779,"schemaVersion":1,"section":"timetable"},{"fetchedAt":1798485780,"schemaVersion":1,"section":"exams"},{"fetchedAt":1798485781,"schemaVersion":1,"section":"courses"},{"fetchedAt":1798485782,"schemaVersion":1,"section":"transcript"},{"fetchedAt":1798485782,"schemaVersion":1,"section":"plan"},{"fetchedAt":1798485783,"schemaVersion":1,"section":"contact"}],"statuses":[{"message":null,"section":"dashboard","status":"fresh","updatedAt":1798485779},{"message":null,"section":"timetable","status":"fresh","updatedAt":1798485779},{"message":null,"section":"exams","status":"fresh","updatedAt":1798485780},{"message":null,"section":"courses","status":"fresh","updatedAt":1798485781},{"message":null,"section":"transcript","status":"fresh","updatedAt":1798485782},{"message":null,"section":"plan","status":"fresh","updatedAt":1798485782},{"message":null,"section":"contact","status":"fresh","updatedAt":1798485783},{"message":"النتيجة غير متاحة بعد — بانتظار تعبئة نموذج التقييم.","section":"result","status":"blocked","updatedAt":1798485783}],"timetable":{"days":[{"cells":[{"entries":[],"span":1,"startSlot":0},{"entries":[],"span":1,"startSlot":1},{"entries":[],"span":1,"startSlot":2},{"entries":[{"course":"فيزياء I","details":["نظري - مج 3","القاعة الخارجية 2"],"groupRoom":"مج 3","kind":"نظري"}],"span":3,"startSlot":3},{"entries":[],"span":1,"startSlot":6},{"entries":[],"span":1,"startSlot":7},{"entries":[],"span":1,"startSlot":8},{"entries":[],"span":1,"startSlot":9}],"day":"السبت"},{"cells":[{"entries":[{"course":"رياضة I","details":["نظري - مج 1","قاعة 136"],"groupRoom":"مج 1","kind":"نظري"}],"span":2,"startSlot":0},{"entries":[{"course":"مصطلحات فنية I","details":["نظري - مج 1","القاعة الخارجية 2"],"groupRoom":"مج 1","kind":"نظري"}],"span":2,"startSlot":2},{"entries":[],"span":1,"startSlot":4},{"entries":[],"span":1,"startSlot":5},{"entries":[],"span":1,"startSlot":6},{"entries":[],"span":1,"startSlot":7},{"entries":[],"span":1,"startSlot":8},{"entries":[],"span":1,"startSlot":9}],"day":"الأحد"},{"cells":[{"entries":[{"course":"حاسوب I","details":["عملي - مج 1","معمل 322"],"groupRoom":"مج 1","kind":"عملي"}],"span":2,"startSlot":0},{"entries":[],"span":1,"startSlot":2},{"entries":[],"span":1,"startSlot":3},{"entries":[],"span":1,"startSlot":4},{"entries":[],"span":1,"startSlot":5},{"entries":[],"span":1,"startSlot":6},{"entries":[],"span":1,"startSlot":7},{"entries":[],"span":1,"startSlot":8},{"entries":[],"span":1,"startSlot":9}],"day":"الإثنين"},{"cells":[{"entries":[],"span":1,"startSlot":0},{"entries":[],"span":1,"startSlot":1},{"entries":[],"span":1,"startSlot":2},{"entries":[],"span":1,"startSlot":3},{"entries":[{"course":"رياضة I","details":["نظري - مج 1","قاعة 216"],"groupRoom":"مج 1","kind":"نظري"}],"span":2,"startSlot":4},{"entries":[],"span":1,"startSlot":6},{"entries":[],"span":1,"startSlot":7},{"entries":[],"span":1,"startSlot":8},{"entries":[],"span":1,"startSlot":9}],"day":"الثلاثاء"},{"cells":[{"entries":[{"course":"حاسوب I","details":["نظري - مج 4","قاعة 234"],"groupRoom":"مج 4","kind":"نظري"}],"span":2,"startSlot":0},{"entries":[{"course":"مصطلحات فنية I","details":["نظري - مج 1","القاعة الخارجية 2"],"groupRoom":"مج 1","kind":"نظري"}],"span":2,"startSlot":2},{"entries":[],"span":1,"startSlot":4},{"entries":[],"span":1,"startSlot":5},{"entries":[],"span":1,"startSlot":6},{"entries":[],"span":1,"startSlot":7},{"entries":[],"span":1,"startSlot":8},{"entries":[],"span":1,"startSlot":9}],"day":"الإربعاء"},{"cells":[{"entries":[{"course":"فيزياء I","details":["عملي - مج 2","معمل الفيزياء"],"groupRoom":"مج 2","kind":"عملي"}],"span":2,"startSlot":0},{"entries":[],"span":1,"startSlot":2},{"entries":[],"span":1,"startSlot":3},{"entries":[],"span":1,"startSlot":4},{"entries":[],"span":1,"startSlot":5},{"entries":[],"span":1,"startSlot":6},{"entries":[],"span":1,"startSlot":7},{"entries":[],"span":1,"startSlot":8},{"entries":[],"span":1,"startSlot":9}],"day":"الخميس"}],"slots":["08:30 - 09:30","09:30 - 10:30","10:30 - 11:30","11:30 - 12:30","12:30 - 01:30","01:30 - 02:30","02:30 - 03:30","03:30 - 04:30","04:30 - 05:30","05:30 - 06:30"],"studentId":"999999999","studentName":"طالب تجريبي","term":"خريف 2027/26"},"transcript":{"major":"القسم العام","studentId":"999999999","studentName":"طالب تجريبي","summary":{"completedCourses":0,"completedUnits":0,"finalGpa":7.75,"finalGpaText":"7.75%","pairs":[{"label":"رقم الفصل","value":"1"},{"label":"مقررات مسجلة","value":"4"},{"label":"وحدات مسجلة","value":"12"},{"label":"المعدل الفصلي","value":"7.75%"},{"label":"مقررات منجزة","value":"0"},{"label":"وحدات منجزة","value":"0"},{"label":"المعدل التراكمي","value":"7.75%"}],"registeredCourses":4,"registeredUnits":12},"terms":[{"courses":[{"code":"م.ع 101","grade":"14","gradeValue":14,"index":1,"name":"رياضة I","points":42,"pointsText":"42","units":3,"unitsText":"3"},{"code":"م.ع 102","grade":"11","gradeValue":11,"index":2,"name":"حاسوب I","points":33,"pointsText":"33","units":3,"unitsText":"3"},{"code":"م.ع 103","grade":"2","gradeValue":2,"index":3,"name":"مصطلحات فنية I","points":6,"pointsText":"6","units":3,"unitsText":"3"},{"code":"م.ع 104","grade":"4","gradeValue":4,"index":4,"name":"فيزياء I","points":12,"pointsText":"12","units":3,"unitsText":"3"}],"name":"خريف 2026/25","note":null},{"courses":[{"code":"م.ع 101","grade":"0","gradeValue":0,"index":1,"name":"رياضة I","points":0,"pointsText":"0","units":3,"unitsText":"3"},{"code":"م.ع 102","grade":"3","gradeValue":3,"index":2,"name":"حاسوب I","points":9,"pointsText":"9","units":3,"unitsText":"3"},{"code":"م.ع 103","grade":"23","gradeValue":23,"index":3,"name":"مصطلحات فنية I","points":69,"pointsText":"69","units":3,"unitsText":"3"},{"code":"م.ع 104","grade":"3","gradeValue":3,"index":4,"name":"فيزياء I","points":9,"pointsText":"9","units":3,"unitsText":"3"}],"name":"ربيع 2026/25","note":null},{"courses":[{"code":"م.ع 101","grade":"0","gradeValue":0,"index":1,"name":"رياضة I","points":0,"pointsText":"0","units":3,"unitsText":"3"},{"code":"م.ع 102","grade":"0","gradeValue":0,"index":2,"name":"حاسوب I","points":0,"pointsText":"0","units":3,"unitsText":"3"},{"code":"م.ع 103","grade":"0","gradeValue":0,"index":3,"name":"مصطلحات فنية I","points":0,"pointsText":"0","units":3,"unitsText":"3"},{"code":"م.ع 104","grade":"0","gradeValue":0,"index":4,"name":"فيزياء I","points":0,"pointsText":"0","units":3,"unitsText":"3"}],"name":"خريف 2027/26","note":"هذا الفصل لا يدخل في حساب المعدلات والإجماليات لأن جميع درجاته صفر."}]}};

const MOCK_ACCOUNTS: AccountRecord[] = [{"accountId":"acc_0000000000000000","studentId":"999999999","displayName":"طالب تجريبي","department":"القسم العام","term":"خريف 2027/26","createdAt":1798470000,"lastUsedAt":1798480000},{"accountId":"acc_1111111111111111","studentId":"888888888","displayName":"طالب تجريبي ٢","department":"قسم الميكانيكا","term":"خريف 2027/26","createdAt":1798000000,"lastUsedAt":1798400000}];
const MOCK_PRESETS: ProviderPreset[] = [{"id":"token-harbor","labelAr":"Token Harbor","descriptionAr":"مزوّد متوافق مع OpenAI. الإعدادات الافتراضية جاهزة (https://tokenharbor.ai/v1 وموديل DeepSeek V4.1 Flash المجاني) — يكفي إدخال مفتاح API.","defaultBaseUrl":"https://tokenharbor.ai/v1","defaultModel":"deepseek-v4.1-flash:free","needsBaseUrl":false,"keyPlaceholder":"thk_live_..."},{"id":"openai","labelAr":"OpenAI","descriptionAr":"خدمة OpenAI الرسمية.","defaultBaseUrl":"https://api.openai.com/v1","defaultModel":"gpt-4o-mini","needsBaseUrl":false,"keyPlaceholder":"sk-..."},{"id":"gemini","labelAr":"Google Gemini","descriptionAr":"واجهة Gemini المتوافقة مع OpenAI من Google AI Studio.","defaultBaseUrl":"https://generativelanguage.googleapis.com/v1beta/openai","defaultModel":"gemini-2.5-flash","needsBaseUrl":false,"keyPlaceholder":"AIza..."},{"id":"openrouter","labelAr":"OpenRouter","descriptionAr":"بوابة واحدة لمئات الموديلات من مزوّدين مختلفين.","defaultBaseUrl":"https://openrouter.ai/api/v1","defaultModel":"","needsBaseUrl":false,"keyPlaceholder":"sk-or-..."},{"id":"groq","labelAr":"Groq","descriptionAr":"استدلال سريع جداً لموديلات Llama وQwen وغيرها.","defaultBaseUrl":"https://api.groq.com/openai/v1","defaultModel":"llama-3.3-70b-versatile","needsBaseUrl":false,"keyPlaceholder":"gsk_..."},{"id":"deepseek","labelAr":"DeepSeek","descriptionAr":"واجهة DeepSeek الرسمية (deepseek-chat و deepseek-reasoner).","defaultBaseUrl":"https://api.deepseek.com/v1","defaultModel":"deepseek-chat","needsBaseUrl":false,"keyPlaceholder":"sk-..."},{"id":"mistral","labelAr":"Mistral AI","descriptionAr":"موديلات Mistral عبر الواجهة الرسمية.","defaultBaseUrl":"https://api.mistral.ai/v1","defaultModel":"mistral-small-latest","needsBaseUrl":false,"keyPlaceholder":"مفتاح Mistral"},{"id":"xai","labelAr":"xAI (Grok)","descriptionAr":"موديلات Grok من xAI.","defaultBaseUrl":"https://api.x.ai/v1","defaultModel":"grok-3-mini","needsBaseUrl":false,"keyPlaceholder":"xai-..."},{"id":"together","labelAr":"Together AI","descriptionAr":"استضافة مفتوحة المصدر لموديلات Llama وQwen وDeepSeek.","defaultBaseUrl":"https://api.together.xyz/v1","defaultModel":"","needsBaseUrl":false,"keyPlaceholder":"مفتاح Together"},{"id":"fireworks","labelAr":"Fireworks AI","descriptionAr":"استدلال سريع لموديلات مفتوحة المصدر.","defaultBaseUrl":"https://api.fireworks.ai/inference/v1","defaultModel":"","needsBaseUrl":false,"keyPlaceholder":"fw_..."},{"id":"cerebras","labelAr":"Cerebras","descriptionAr":"استدلال فائق السرعة على معالجات Cerebras.","defaultBaseUrl":"https://api.cerebras.ai/v1","defaultModel":"llama-3.3-70b","needsBaseUrl":false,"keyPlaceholder":"csk-..."},{"id":"perplexity","labelAr":"Perplexity","descriptionAr":"موديلات Sonar المتصلة بالبحث على الويب.","defaultBaseUrl":"https://api.perplexity.ai","defaultModel":"sonar","needsBaseUrl":false,"keyPlaceholder":"pplx-..."},{"id":"moonshot","labelAr":"Moonshot AI (Kimi)","descriptionAr":"موديلات Kimi من Moonshot AI.","defaultBaseUrl":"https://api.moonshot.ai/v1","defaultModel":"","needsBaseUrl":false,"keyPlaceholder":"sk-..."},{"id":"zhipu","labelAr":"Z.ai (GLM)","descriptionAr":"موديلات GLM من Z.ai.","defaultBaseUrl":"https://api.z.ai/api/paas/v4","defaultModel":"glm-4.5-flash","needsBaseUrl":false,"keyPlaceholder":"مفتاح Z.ai"},{"id":"dashscope","labelAr":"Alibaba Qwen (DashScope)","descriptionAr":"موديلات Qwen عبر واجهة DashScope المتوافقة مع OpenAI.","defaultBaseUrl":"https://dashscope-intl.aliyuncs.com/compatible-mode/v1","defaultModel":"qwen-plus","needsBaseUrl":false,"keyPlaceholder":"sk-..."},{"id":"github","labelAr":"GitHub Models","descriptionAr":"تجربة موديلات متعددة عبر GitHub Models.","defaultBaseUrl":"https://models.github.ai/inference","defaultModel":"openai/gpt-4o-mini","needsBaseUrl":false,"keyPlaceholder":"github_pat_..."},{"id":"nebius","labelAr":"Nebius AI Studio","descriptionAr":"استدلال لموديلات مفتوحة المصدر.","defaultBaseUrl":"https://api.studio.nebius.com/v1","defaultModel":"","needsBaseUrl":false,"keyPlaceholder":"مفتاح Nebius"},{"id":"sambanova","labelAr":"SambaNova","descriptionAr":"استدلال سريع لموديلات مفتوحة المصدر.","defaultBaseUrl":"https://api.sambanova.ai/v1","defaultModel":"","needsBaseUrl":false,"keyPlaceholder":"مفتاح SambaNova"},{"id":"ollama","labelAr":"Ollama (محلي)","descriptionAr":"موديلات محلية على جهازك عبر Ollama — ضع أي قيمة للمفتاح (مثل ollama).","defaultBaseUrl":"http://localhost:11434/v1","defaultModel":"llama3.2","needsBaseUrl":false,"keyPlaceholder":"ollama"},{"id":"lmstudio","labelAr":"LM Studio (محلي)","descriptionAr":"موديلات محلية عبر LM Studio — ضع أي قيمة للمفتاح.","defaultBaseUrl":"http://localhost:1234/v1","defaultModel":"","needsBaseUrl":false,"keyPlaceholder":"lm-studio"},{"id":"vllm","labelAr":"vLLM (محلي)","descriptionAr":"خادم vLLM محلي متوافق مع OpenAI — ضع أي قيمة للمفتاح.","defaultBaseUrl":"http://localhost:8000/v1","defaultModel":"","needsBaseUrl":false,"keyPlaceholder":"vllm"},{"id":"openai-compatible","labelAr":"مزوّد آخر (إضافة مزوّد)","descriptionAr":"أضف عنوان الخدمة (Base URL) يدوياً لأي مزوّد متوافق مع OpenAI.","defaultBaseUrl":"","defaultModel":"","needsBaseUrl":true,"keyPlaceholder":"مفتاح API"}];
const MOCK_SETTINGS: AiSettings = {"providerId":"","baseUrl":"","model":"","toolMode":"auto","includeContact":false,"redactPersonal":true,"customInstructions":"","models":[],"supportsTools":null};
const MOCK_CONVS: Conversation[] = [{"id":"conv_mock_1","accountId":"acc_0000000000000000","title":"متى امتحاناتي القادمة؟ وكم بقي عليها؟","createdAt":1798479300,"updatedAt":1798479400},{"id":"conv_mock_2","accountId":"acc_0000000000000000","title":"ملخص الحضور والغياب","createdAt":1798478000,"updatedAt":1798478100}];
const MOCK_MESSAGES: ChatMessage[] = [{"id":"msg_mock_1","conversationId":"conv_mock_1","role":"user","content":"متى امتحاناتي القادمة؟ وكم بقي عليها؟","name":null,"toolCallId":null,"metaJson":null,"createdAt":1798479310},{"id":"msg_mock_2","conversationId":"conv_mock_1","role":"assistant","content":"","name":null,"toolCallId":null,"metaJson":"{\"toolCalls\":[{\"id\":\"call_mock1\",\"name\":\"get_exams\",\"arguments\":\"{}\"}],\"model\":\"deepseek-v4.1-flash:free\"}","createdAt":1798479311},{"id":"msg_mock_3","conversationId":"conv_mock_1","role":"tool","content":"{\"count\":6}","name":"get_exams","toolCallId":"call_mock1","metaJson":"{\"args\":\"{}\",\"ok\":true,\"summary\":\"جدول الامتحانات: 6 مواعيد\"}","createdAt":1798479312},{"id":"msg_mock_4","conversationId":"conv_mock_1","role":"assistant","content":"عندك **6 امتحانات نهائية** في فصل خريف 2027/26، وهذا جدولها:\n\n| # | المقرر | اليوم | التاريخ | كم بقي |\n|---|--------|------|---------|--------|\n| 1 | رياضة 1 (ع26102) | السبت | 02/01/2027 | **بعد 5 أيام** |\n| 2 | برمجة 1 (ع26103) | الاثنين | 04/01/2027 | بعد 7 أيام |\n| 3 | مهارات عامة (ع26106) | الخميس | 07/01/2027 | بعد 10 أيام |\n\n📌 **أقرب امتحان:** رياضة 1 يوم السبت القادم 02/01/2027 — بقي له 5 أيام فقط.","name":null,"toolCallId":null,"metaJson":"{\"model\":\"deepseek-v4.1-flash:free\",\"toolRounds\":1,\"fallback\":false}","createdAt":1798479320}];

const params = () => new URLSearchParams(window.location.search);

export function mockRequested(): boolean {
  return import.meta.env.DEV && params().has('mock');
}

const SCREENS: Screen[] = [
  'dashboard',
  'timetable',
  'exams',
  'courses',
  'transcript',
  'plan',
  'contact',
  'result',
  'announcements',
  'chat',
  'settings',
];

export function mockBootConfig(): {
  theme: 'light' | 'dark';
  screen: Screen;
  showPhoto: boolean;
  chatOpen: boolean;
  login: boolean;
  conv: string | null;
} {
  const q = params();
  const screenRaw = q.get('screen') ?? 'dashboard';
  const screen = (SCREENS as string[]).includes(screenRaw) ? (screenRaw as Screen) : 'dashboard';
  return {
    theme: q.get('theme') === 'dark' ? 'dark' : 'light',
    screen,
    showPhoto: q.get('photo') !== '0',
    chatOpen: q.get('chat') === '1',
    login: q.get('login') === '1',
    conv: q.get('conv'),
  };
}

function err(code: string, message: string, retryAfterSecs?: number): never {
  const detail: { code: string; message: string; retryAfterSecs?: number } = { code, message };
  if (retryAfterSecs != null) detail.retryAfterSecs = retryAfterSecs;
  throw detail;
}

// ------------------------------------------------------- 1.2.0 mock state

let mockThreshold = 25;
let mockHasPin = mockRequested() && (params().get('pin') === '1' || params().get('lock') === '1');
let mockLocked = mockRequested() && params().get('lock') === '1';
let mockPin = '';
let mockPinFailures = 0;
let mockPinBlockedUntil = 0;

// Mirrors the backend's free attempts + exponential PIN throttle so the lock
// screen's retry-after UI can be exercised in mock mode.
function mockPinCheck(pin: string): void {
  const now = Date.now();
  if (mockPinBlockedUntil > now) {
    const secs = Math.max(1, Math.ceil((mockPinBlockedUntil - now) / 1000));
    err('pin_throttled', `محاولات كثيرة غير صحيحة. أعد المحاولة بعد ${secs} ثانية.`, secs);
  }
  if (!/^\d{4,8}$/.test(pin)) {
    err('invalid_pin', 'رمز PIN غير صحيح.');
  }
  if (mockPin !== '' && pin !== mockPin) {
    mockPinFailures += 1;
    if (mockPinFailures > 3) {
      const delay = Math.min(2 * 2 ** (mockPinFailures - 4), 300);
      mockPinBlockedUntil = now + delay * 1000;
      err('pin_throttled', `محاولات كثيرة غير صحيحة. أعد المحاولة بعد ${delay} ثانية.`, delay);
    }
    err('invalid_pin', 'رمز PIN غير صحيح.');
  }
  mockPinFailures = 0;
  mockPinBlockedUntil = 0;
}
let mockReminders: RemindersSettings = {
  enabled: false,
  lectures: true,
  exams: true,
  announcements: true,
  changes: true,
  autostart: false,
};

const MOCK_ANNOUNCEMENTS: Announcement[] = [
  {
    id: 101,
    category: 'إعلانات الدراسة',
    title: 'بدء الدراسة للفصل الدراسي ربيع 2026/27',
    excerpt: 'تعلن الكلية عن بدء الدراسة للفصل الدراسي ربيع 2026/27 يوم الأحد الموافق 2027/02/14.',
    body:
      'تعلن الكلية عن بدء الدراسة للفصل الدراسي ربيع 2026/27 يوم الأحد الموافق 2027/02/14.\n\nيرجى من جميع الطلبة مراجعة جداول المحاضرات والتأكد من التسجيل في المقررات قبل بدء الدراسة.\n\nمع تمنياتنا للجميع بالتوفيق.',
    dateText: '28/12/2026',
    publishedAt: null,
    url: 'https://cit.edu.ly/sitepages/announcement.php?id=101',
    fetchedAt: 1798480000,
  },
  {
    id: 100,
    category: 'الامتحانات',
    title: 'جدول الامتحانات النهائية للفصل الدراسي خريف 2027/26',
    excerpt: 'نشرت الكلية جدول الامتحانات النهائية للفصل الدراسي خريف 2027/26، يرجى الاطلاع على الجدول.',
    body:
      'نشرت الكلية جدول الامتحانات النهائية للفصل الدراسي خريف 2027/26.\n\nيرجى من الطلبة الاطلاع على الجدول والتأكد من مواعيد امتحاناتهم من خلال بوابة الطالب.\n\nنتمنى للجميع النجاح.',
    dateText: '21/12/2026',
    publishedAt: null,
    url: 'https://cit.edu.ly/sitepages/announcement.php?id=100',
    fetchedAt: 1798480000,
  },
  {
    id: 99,
    category: 'التسجيل',
    title: 'فتح باب التسجيل للفصل الدراسي ربيع 2026/27',
    excerpt: 'يُفتح باب التسجيل إلكترونياً عبر بوابة الطالب اعتباراً من يوم الأحد القادم.',
    body:
      'يُفتح باب التسجيل للفصل الدراسي ربيع 2026/27 إلكترونياً عبر بوابة الطالب.\n\nيرجى الالتزام بالمواعيد المحددة لكل قسم.\n\nللاستفسار يرجى مراجعة مكتب شؤون الطلاب.',
    dateText: '14/12/2026',
    publishedAt: null,
    url: 'https://cit.edu.ly/sitepages/announcement.php?id=99',
    fetchedAt: 1798480000,
  },
];

const ABSENCE_ORDER: Record<AbsenceLevel, number> = {
  unknown: 0,
  safe: 1,
  near: 2,
  deprived: 3,
};

function buildAbsence(threshold: number): AbsenceReport {
  const page = MOCK_CACHED.courses;
  const courses: CourseAbsence[] = (page?.courses ?? []).map((course) => {
    const stats: AbsenceStat[] = course.attendanceStats.map((s) => {
      const percent = s.percent;
      let level: AbsenceLevel = 'unknown';
      if (percent != null && Number.isFinite(percent)) {
        if (percent > threshold + 1e-9) level = 'deprived';
        else if (percent >= threshold * 0.8 - 1e-9) level = 'near';
        else level = 'safe';
      }
      const allowedHours =
        s.registeredHours != null ? Math.round(((threshold / 100) * s.registeredHours) * 100) / 100 : null;
      const remainingHours =
        allowedHours != null ? Math.max(0, Math.floor(allowedHours - (s.absent ?? 0))) : null;
      return {
        label: s.label,
        percent,
        threshold,
        allowedHours,
        absentHours: s.absent ?? null,
        remainingHours,
        level,
      };
    });
    const level = stats.reduce<AbsenceLevel>(
      (acc, s) => (ABSENCE_ORDER[s.level] > ABSENCE_ORDER[acc] ? s.level : acc),
      'unknown',
    );
    const percents = stats.map((s) => s.percent).filter((p): p is number => p != null);
    const worstPercent = percents.length > 0 ? Math.max(...percents) : null;
    return {
      key: course.key,
      code: course.code,
      name: course.name,
      level,
      worstPercent,
      stats,
    };
  });
  let deprivedCount = 0;
  let nearCount = 0;
  let evaluatedCount = 0;
  for (const c of courses) {
    if (c.stats.some((s) => s.level !== 'unknown')) evaluatedCount += 1;
    if (c.level === 'deprived') deprivedCount += 1;
    else if (c.level === 'near') nearCount += 1;
  }
  const m = MOCK_CACHED.dashboard?.metricsTyped;
  return {
    threshold,
    courses,
    deprivedCount,
    nearCount,
    evaluatedCount,
    overallPercent: m?.absencePercent ?? null,
    overallHours: m?.absenceHours ?? null,
  };
}

function buildBriefing(): TodayBriefing {
  const now = new Date();
  const weekdays = ['الأحد', 'الإثنين', 'الثلاثاء', 'الأربعاء', 'الخميس', 'الجمعة', 'السبت'];
  const weekday = weekdays[now.getDay()] ?? '';
  const nowMinutes = now.getHours() * 60 + now.getMinutes();

  const parseSlot = (slot: string): { start: number; end: number } | null => {
    const m = /(\d{1,2}):(\d{2})\s*-\s*(\d{1,2}):(\d{2})/.exec(slot);
    if (!m) return null;
    const toMin = (h: string, min: string) => {
      let hh = Number(h);
      if (hh < 7) hh += 12; // schedule times are 08:30..06:30 (PM after noon)
      return hh * 60 + Number(min);
    };
    return { start: toMin(m[1], m[2]), end: toMin(m[3], m[4]) };
  };
  const hhmm = (mins: number) => {
    const h24 = Math.floor(mins / 60) % 24;
    const mm = mins % 60;
    const suffix = h24 >= 12 ? 'PM' : 'AM';
    const h12 = h24 % 12 === 0 ? 12 : h24 % 12;
    return `${String(h12).padStart(2, '0')}:${String(mm).padStart(2, '0')} ${suffix}`;
  };

  let nextLecture: TodayBriefing['nextLecture'] = null;
  const tt = MOCK_CACHED.timetable;
  if (tt) {
    const day = tt.days.find((d) => d.day === weekday);
    if (day) {
      for (const cell of day.cells) {
        const slot = parseSlot(tt.slots[cell.startSlot] ?? '');
        if (!slot) continue;
        const endSlot = parseSlot(tt.slots[cell.startSlot + cell.span - 1] ?? '') ?? slot;
        if (endSlot.end <= nowMinutes) continue;
        for (const entry of cell.entries) {
          const ongoing = slot.start <= nowMinutes;
          nextLecture = {
            course: entry.course,
            kind: entry.kind ?? null,
            location: entry.details[1] ?? entry.groupRoom ?? null,
            state: ongoing ? 'ongoing' : 'upcoming',
            startTime: hhmm(slot.start),
            endTime: hhmm(endSlot.end),
            minutes: ongoing ? Math.max(0, endSlot.end - nowMinutes) : Math.max(0, slot.start - nowMinutes),
          };
          break;
        }
        if (nextLecture) break;
      }
    }
  }

  let nextExam: TodayBriefing['nextExam'] = null;
  const exams = MOCK_CACHED.exams?.exams ?? [];
  const todayStart = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  for (const ex of exams) {
    const dateText = ex.date ?? '';
    const m = /^(\d{2})\/(\d{2})\/(\d{4})$/.exec(dateText);
    if (!m) continue;
    const d = new Date(Number(m[3]), Number(m[2]) - 1, Number(m[1])).getTime();
    const daysLeft = Math.round((d - todayStart) / 86_400_000);
    if (daysLeft < 0) continue;
    if (!nextExam || daysLeft < nextExam.daysLeft) {
      nextExam = {
        courseName: ex.courseName ?? '',
        courseCode: ex.courseCode ?? '',
        dateText,
        dateIso: `${m[3]}-${m[2]}-${m[1]}`,
        daysLeft,
      };
    }
  }

  const report = buildAbsence(mockThreshold);
  const risky = report.courses
    .filter((c) => c.level === 'deprived' || c.level === 'near')
    .sort((a, b) => ABSENCE_ORDER[b.level] - ABSENCE_ORDER[a.level] || (b.worstPercent ?? 0) - (a.worstPercent ?? 0));
  const top = risky[0];
  const absence =
    top && top.worstPercent != null
      ? { course: top.name, percent: top.worstPercent, threshold: mockThreshold, level: top.level }
      : null;

  return { weekday, nextLecture, nextExam, absence };
}

function mockGpa(): GpaOverview {
  const page = MOCK_CACHED.courses;
  return {
    trend: [
      { term: 'خريف 2026/25', gpa: 7.75, units: 12 },
      { term: 'ربيع 2026/25', gpa: 7.25, units: 12 },
    ],
    cumulativeGpa: 7.5,
    cumulativePoints: 180,
    cumulativeUnits: 24,
    cumulativeAvailable: true,
    cumulativeNote: null,
    currentCourses: (page?.courses ?? []).map((c) => ({
      key: c.key,
      code: c.code,
      name: c.name,
      units: c.units ?? 0,
    })),
    gradeScale: [14, 12, 10, 8, 6, 4, 2, 0].map((v) => ({ value: v, label: String(v) })),
  };
}

function mockSimulate(selections: GpaSelection[]): GpaSimulation {
  const overview = mockGpa();
  const unitsOf = new Map(overview.currentCourses.map((c) => [c.key, c.units]));
  let termUnits = 0;
  let termPoints = 0;
  for (const sel of selections) {
    if (!Number.isFinite(sel.gradeValue) || sel.gradeValue < 0 || sel.gradeValue > 100) {
      err('invalid', 'قيمة التقدير المتوقع غير صالحة.');
    }
    const units = unitsOf.get(sel.key);
    if (units == null) continue;
    termUnits += units;
    termPoints += sel.gradeValue * units;
  }
  const r2 = (v: number) => Math.round(v * 100) / 100;
  const projectedUnits = overview.cumulativeUnits + termUnits;
  const projectedPoints = overview.cumulativePoints + termPoints;
  return {
    termGpa: termUnits > 0 ? r2(termPoints / termUnits) : null,
    cumulativeGpa: projectedUnits > 0 ? r2(projectedPoints / projectedUnits) : null,
    termUnits,
    termPoints,
    projectedUnits,
    projectedPoints,
    cumulativeAvailable: true,
    cumulativeNote: null,
  };
}

function mockSecurity(): SecurityStatus {
  return { hasPin: mockHasPin, locked: mockLocked };
}

function mockLoginValue(): { accountId: string | null; cached: CachedData | null; locked: boolean } {
  const cfg = mockBootConfig();
  if (mockLocked) return { accountId: null, cached: null, locked: true };
  if (cfg.login) return { accountId: null, cached: null, locked: false };
  return { accountId: MOCK_ACCOUNTS[0].accountId, cached: MOCK_CACHED, locked: false };
}

export async function mockInvoke<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const result = <U,>(value: U): T => value as unknown as T;

  switch (cmd) {
    case 'bootstrap':
      return result(mockLoginValue());
    case 'get_cached':
      return result(MOCK_CACHED);
    case 'list_accounts':
      return result(MOCK_ACCOUNTS);
    case 'sync_now':
      return result(null);
    case 'logout':
    case 'forget_account':
      return result(null);
    case 'login':
    case 'login_saved':
      return result(
        err(
          'invalid_credentials',
          'وضع المعاينة التجريبي: تسجيل الدخول غير مفعّل.',
        ),
      );
    case 'assistant_state':
      return result<AssistantStateInfo>({
        settings: MOCK_SETTINGS,
        hasApiKey: false,
        presets: MOCK_PRESETS,
      });
    case 'assistant_save_settings': {
      const next = { ...MOCK_SETTINGS, ...(args.settings as AiSettings) };
      return result(next);
    }
    case 'assistant_save_api_key':
      return result(true);
    case 'assistant_delete_api_key':
      return result(false);
    case 'assistant_has_api_key':
      return result(true);
    case 'assistant_test_connection':
      return result<ConnectionCheck>({
        ok: true,
        models: MOCK_SETTINGS.models,
        modelsEndpoint: true,
        message: 'تم الاتصال بالمزوّد بنجاح.',
      });
    case 'assistant_list_models':
      return result(MOCK_SETTINGS.models);
    case 'assistant_list_conversations':
      return result(MOCK_CONVS);
    case 'assistant_conversation_messages': {
      const id = args.conversationId as string;
      return result(id === 'conv_mock_1' ? MOCK_MESSAGES : []);
    }
    case 'assistant_rename_conversation':
    case 'assistant_delete_conversation':
    case 'assistant_cancel':
      return result(null);
    case 'assistant_active_turn':
      return result(null);
    case 'assistant_send':
      return result(null);
    case 'export_pdf': {
      const name = 'جدول المحاضرات - خريف 2027-26 - 2026-12-28.pdf';
      return result({
        path: 'C:\\Users\\Aziz\\Documents\\CIT Student\\' + name,
        fileName: name,
        section: args.section as string,
      });
    }
    case 'print_ready':
    case 'share_exported_file':
    case 'open_exported_file':
    case 'open_latest_release':
    case 'android_exit_app':
      return result(null);
    case 'begin_export_pdf':
      return result({ token: 'mock-token' });
    case 'runtime_info':
      return result({ platform: 'windows', version: '1.3.0' });
    case 'android_request_reminder_permissions':
      return result({ notifications: true, exactAlarm: true });
    case 'check_update': {
      const showUpdate = params().get('update') === '1';
      return result({
        available: showUpdate,
        currentVersion: '1.3.0',
        latestVersion: showUpdate ? 'v1.4.0' : 'v1.3.0',
        url: 'https://github.com/imaz207/cit-student-app/releases/latest',
      });
    }
    case 'open_feedback':
      return result(null);

    // --------------------------------------------------------- announcements
    case 'announcements_cached':
      return result<AnnouncementCache>({
        items: MOCK_ANNOUNCEMENTS,
        lastCheckedAt: 1798480000,
      });
    case 'announcements_sync':
      return result({
        items: MOCK_ANNOUNCEMENTS,
        newIds: [101],
        checkedAt: Math.floor(Date.now() / 1000),
      });
    case 'announcements_open':
      return result(null);

    // ------------------------------------------------------------------ study
    case 'study_settings_get':
      return result<StudySettings>({ absenceThreshold: mockThreshold });
    case 'study_settings_set': {
      const s = args.settings as StudySettings;
      const v = Number(s?.absenceThreshold);
      if (!Number.isFinite(v) || v <= 0 || v > 100) {
        return result(err('invalid', 'حد الحرمان يجب أن يكون بين 0 و100.'));
      }
      mockThreshold = Math.round(v * 100) / 100;
      return result<StudySettings>({ absenceThreshold: mockThreshold });
    }
    case 'absence_report':
      return result(buildAbsence(mockThreshold));
    case 'today_briefing':
      return result(buildBriefing());
    case 'gpa_overview':
      return result(mockGpa());
    case 'gpa_simulate':
      return result(mockSimulate((args.selections as GpaSelection[]) ?? []));
    case 'calendar_export': {
      const kind = (args.kind as string) === 'exams' ? 'exams' : 'timetable';
      const events =
        kind === 'exams'
          ? (MOCK_CACHED.exams?.exams?.length ?? 0)
          : (MOCK_CACHED.timetable?.days ?? []).reduce(
              (n, d) => n + d.cells.reduce((m, c) => m + c.entries.length, 0),
              0,
            );
      const fileName =
        kind === 'exams'
          ? 'جدول الامتحانات - خريف 2027-26.ics'
          : 'جدول المحاضرات - خريف 2027-26.ics';
      return result<CalendarExportResult>({
        kind,
        path: 'C:\\Users\\Aziz\\Documents\\CIT Student\\' + fileName,
        fileName,
        events,
      });
    }

    // -------------------------------------------------------------- reminders
    case 'reminders_settings_get':
      return result(mockReminders);
    case 'reminders_settings_set': {
      const next = { ...mockReminders, ...(args.settings as RemindersSettings) };
      if (!next.enabled) next.autostart = false;
      mockReminders = next;
      return result(mockReminders);
    }
    case 'reminder_test':
      return result(null);

    // --------------------------------------------------------------- security
    case 'security_status':
      return result(mockSecurity());
    case 'security_set_pin': {
      const pin = String(args.pin ?? '');
      const current = args.currentPin == null ? null : String(args.currentPin);
      if (!/^\d{4,8}$/.test(pin)) {
        return result(err('invalid_pin', 'رمز PIN يجب أن يتكوّن من 4 إلى 8 أرقام.'));
      }
      if (mockHasPin && current != null && current !== mockPin && mockPin !== '') {
        mockPinCheck(current);
      }
      mockPin = pin;
      mockHasPin = true;
      mockPinFailures = 0;
      mockPinBlockedUntil = 0;
      return result(mockSecurity());
    }
    case 'security_clear_pin': {
      const pin = String(args.pin ?? '');
      if (mockHasPin && pin !== mockPin && mockPin !== '') {
        mockPinCheck(pin);
      }
      mockHasPin = false;
      mockPin = '';
      mockLocked = false;
      mockPinFailures = 0;
      mockPinBlockedUntil = 0;
      return result(mockSecurity());
    }
    case 'security_verify_pin': {
      const pin = String(args.pin ?? '');
      mockPinCheck(pin);
      mockLocked = false;
      return result(mockSecurity());
    }
    case 'security_lock': {
      if (mockHasPin) mockLocked = true;
      return result(mockSecurity());
    }
    default:
      return result(err('mock', `أمر غير معروف في وضع المعاينة: ${cmd}`));
  }
}
