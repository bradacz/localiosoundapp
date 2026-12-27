export type HelpTopicId =
  | 'first-track'
  | 'providers-credits'
  | 'prompts-style-dna'
  | 'playback-selection'
  | 'editing-processing'
  | 'video-export'
  | 'library-curator'
  | 'projects-files'
  | 'account-privacy'
  | 'updates-troubleshooting'
  | 'keyboard-shortcuts';

export type HelpActionId =
  | 'go-studio'
  | 'go-library'
  | 'go-providers'
  | 'go-queue'
  | 'go-account'
  | 'open-about'
  | 'open-diagnostics'
  | 'open-report-bug'
  | 'check-updates'
  | 'verify-tracks';

export interface HelpActionRef {
  id: HelpActionId;
  label: string;
}

export interface HelpArticle {
  id: HelpTopicId;
  title: string;
  summary: string;
  synonyms: string[];
  goal: string;
  prerequisites: string[];
  steps: string[];
  expectedResult: string;
  troubleshooting: string[];
  relatedTopics: HelpTopicId[];
  actions?: HelpActionRef[];
  minVersion?: string;
}
