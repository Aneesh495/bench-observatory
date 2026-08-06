import type {
  AcceptanceGateReport,
  AdjustedPairedTest,
  AuditChainResponse,
  CampaignBundlePayload,
  CampaignDiffReport,
  CampaignListItem,
  CampaignSummary,
  DiagnosticsBundle,
  GradingVerdict,
  HardPatchDemoResult,
  HealthResponse,
  LeakageReport,
  NegativeControlReport,
  OciBundleExport,
  PortfolioMatrixReport,
  RecoveryReport,
  SandboxSecurityAudit,
  SealedSuiteManifest,
  StabilityMatrixReport,
  SubjectCapabilityProfile,
  SubjectSimilarityPair,
  SuiteOverview,
  TaskDomain,
  TaskSubjectMatrix,
  VarianceDecompositionReport,
  VerdictStatus,
  VerdictWithExecution,
  VerificationReport,
} from "../types/observatory";

export class ApiClientError extends Error {
  readonly code: string;
  readonly category: string;
  readonly status: number;

  constructor(status: number, code: string, category: string, message: string) {
    super(message);
    this.status = status;
    this.code = code;
    this.category = category;
  }
}

async function requestJson<T>(url: string, init?: RequestInit): Promise<T> {
  const resp = await fetch(url, {
    headers: { "Content-Type": "application/json" },
    ...init,
  });
  if (!resp.ok) {
    let code = "E_HTTP";
    let category = "adapter_error";
    let msg = `HTTP ${resp.status}`;
    try {
      const errBody = (await resp.json()) as {
        code?: string;
        category?: string;
        message?: string;
      };
      if (errBody.code) code = errBody.code;
      if (errBody.category) category = errBody.category;
      if (errBody.message) msg = errBody.message;
    } catch {
      // keep HTTP fallback
    }
    throw new ApiClientError(resp.status, code, category, msg);
  }
  return (await resp.json()) as T;
}

export const observatoryApi = {
  getHealth: () => requestJson<HealthResponse>("/api/health"),

  getSuite: (split = "all", domain?: TaskDomain) => {
    const params = new URLSearchParams({ split });
    if (domain) params.set("domain", domain);
    return requestJson<SuiteOverview>(`/api/suite?${params.toString()}`);
  },

  getTaskDetail: (taskId: string) =>
    requestJson<Record<string, unknown>>(`/api/suite/tasks/${encodeURIComponent(taskId)}`),

  authorTask: (draft: Record<string, unknown>) =>
    requestJson<Record<string, unknown>>("/api/suite/author", {
      method: "POST",
      body: JSON.stringify(draft),
    }),

  sealSuite: () =>
    requestJson<SealedSuiteManifest>("/api/suite/seal", { method: "POST" }),

  getLeakageReport: () => requestJson<LeakageReport>("/api/suite/leakage"),

  getSandboxProbes: () => requestJson<SandboxSecurityAudit>("/api/sandbox/probes"),

  listCampaigns: () => requestJson<CampaignListItem[]>("/api/campaigns"),

  runCampaign: (split: string, campaignId?: string) =>
    requestJson<{
      dir_name: string;
      summary: CampaignSummary;
      verification: VerificationReport;
    }>("/api/campaigns/run", {
      method: "POST",
      body: JSON.stringify({ split, campaign_id: campaignId }),
    }),

  runHardPatchDemo: () =>
    requestJson<HardPatchDemoResult>("/api/campaigns/demo", { method: "POST" }),

  getCampaignBundle: (id: string) =>
    requestJson<CampaignBundlePayload>(`/api/campaigns/${encodeURIComponent(id)}/bundle`),

  getCampaignVerdicts: (
    id: string,
    opts?: {
      subjectId?: string;
      domain?: TaskDomain;
      status?: VerdictStatus;
      falseCompletionOnly?: boolean;
      limit?: number;
    }
  ) => {
    const params = new URLSearchParams();
    if (opts?.subjectId) params.set("subject_id", opts.subjectId);
    if (opts?.domain) params.set("domain", opts.domain);
    if (opts?.status) params.set("status", opts.status);
    if (opts?.falseCompletionOnly) params.set("false_completion_only", "true");
    if (opts?.limit) params.set("limit", String(opts.limit));
    return requestJson<VerdictWithExecution[]>(
      `/api/campaigns/${encodeURIComponent(id)}/verdicts?${params.toString()}`
    );
  },

  verifyCampaign: (id: string) =>
    requestJson<VerificationReport>(
      `/api/campaigns/${encodeURIComponent(id)}/verify`,
      { method: "POST" }
    ),

  runNegativeControls: (id: string) =>
    requestJson<NegativeControlReport>(
      `/api/campaigns/${encodeURIComponent(id)}/neg-controls`,
      { method: "POST" }
    ),

  rejudgeCampaign: (id: string, judgeId: string) =>
    requestJson<CampaignSummary>(
      `/api/campaigns/${encodeURIComponent(id)}/rejudge`,
      { method: "POST", body: JSON.stringify({ judge_id: judgeId }) }
    ),

  replayVerdict: (id: string, taskId: string, subjectId: string, seed: number) =>
    requestJson<GradingVerdict>(
      `/api/campaigns/${encodeURIComponent(id)}/replay`,
      {
        method: "POST",
        body: JSON.stringify({ task_id: taskId, subject_id: subjectId, seed }),
      }
    ),

  exportCampaign: (id: string) =>
    requestJson<Record<string, unknown>>(
      `/api/campaigns/${encodeURIComponent(id)}/export`
    ),

  getDiagnostics: (id: string) =>
    requestJson<DiagnosticsBundle>(
      `/api/campaigns/${encodeURIComponent(id)}/diagnostics`
    ),

  diffCampaigns: (baseline: string, candidate: string) =>
    requestJson<CampaignDiffReport>(
      `/api/campaigns/diff?baseline=${encodeURIComponent(baseline)}&candidate=${encodeURIComponent(candidate)}`
    ),

  getTaskMatrix: (id: string) =>
    requestJson<TaskSubjectMatrix>(
      `/api/campaigns/${encodeURIComponent(id)}/matrix`
    ),

  getPowerAnalysis: (id: string) =>
    requestJson<AdjustedPairedTest[]>(
      `/api/campaigns/${encodeURIComponent(id)}/power`
    ),

  getAuditChain: (id: string) =>
    requestJson<AuditChainResponse>(
      `/api/campaigns/${encodeURIComponent(id)}/audit-chain`
    ),

  getSimilarity: (id: string) =>
    requestJson<SubjectSimilarityPair[]>(
      `/api/campaigns/${encodeURIComponent(id)}/similarity`
    ),

  getTaskOciExport: (taskId: string) =>
    requestJson<OciBundleExport>(
      `/api/suite/tasks/${encodeURIComponent(taskId)}/oci`
    ),

  getGates: (id: string) =>
    requestJson<AcceptanceGateReport>(
      `/api/campaigns/${encodeURIComponent(id)}/gates`
    ),

  getPortfolioMatrix: () =>
    requestJson<PortfolioMatrixReport>("/api/campaigns/matrix-summary"),

  recoverBundle: (id: string) =>
    requestJson<RecoveryReport>(
      `/api/campaigns/${encodeURIComponent(id)}/recover`,
      { method: "POST" }
    ),

  getStabilityMatrix: (id: string) =>
    requestJson<StabilityMatrixReport>(
      `/api/campaigns/${encodeURIComponent(id)}/stability`
    ),

  getVarianceAnova: (id: string) =>
    requestJson<VarianceDecompositionReport[]>(
      `/api/campaigns/${encodeURIComponent(id)}/variance`
    ),

  getSubjectProfiles: (id: string) =>
    requestJson<SubjectCapabilityProfile[]>(
      `/api/campaigns/${encodeURIComponent(id)}/profiles`
    ),
};
