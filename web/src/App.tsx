import React, { useCallback, useEffect, useState } from "react";
import { ApiClientError, observatoryApi } from "./api/client";
import type {
  AcceptanceGateReport,
  AdjustedPairedTest,
  AuditChainResponse,
  CampaignBundlePayload,
  CampaignDiffReport,
  CampaignListItem,
  DiagnosticsBundle,
  HardPatchDemoResult,
  HealthResponse,
  LeakageReport,
  OciBundleExport,
  PortfolioMatrixReport,
  RecoveryReport,
  SandboxSecurityAudit,
  StabilityMatrixReport,
  SubjectCapabilityProfile,
  SubjectSimilarityPair,
  SuiteOverview,
  TaskDomain,
  TaskSubjectMatrix,
  VarianceDecompositionReport,
  VerdictStatus,
  VerdictWithExecution,
} from "./types/observatory";
import { OverviewView } from "./views/OverviewView";
import { HardPatchDemoView } from "./views/HardPatchDemoView";
import { FailuresAndReplayView } from "./views/FailuresAndReplayView";
import { PairedComparisonView } from "./views/PairedComparisonView";
import { TaskAuthoringView } from "./views/TaskAuthoringView";
import { VerificationAndSecurityView } from "./views/VerificationAndSecurityView";
import { DiagnosticsView } from "./views/DiagnosticsView";
import { CampaignDiffView } from "./views/CampaignDiffView";
import { SuiteCatalogView } from "./views/SuiteCatalogView";
import { AuditAndPowerView } from "./views/AuditAndPowerView";
import { OciAndSandboxView } from "./views/OciAndSandboxView";
import { PortfolioMatrixView } from "./views/PortfolioMatrixView";
import { SubjectProfilesView } from "./views/SubjectProfilesView";
import { TelemetrySummaryView } from "./views/TelemetrySummaryView";
import { TaskDetailModal } from "./components/TaskDetailModal";
import { LiveCampaignModal } from "./components/LiveCampaignModal";

type TabId =
  | "overview"
  | "demo"
  | "failures"
  | "paired"
  | "diagnostics"
  | "power"
  | "telemetry"
  | "profiles"
  | "portfolio"
  | "diff"
  | "catalog"
  | "oci"
  | "authoring"
  | "verification";

export const App: React.FC = () => {
  const [tab, setTab] = useState<TabId>("overview");
  const [health, setHealth] = useState<HealthResponse | null>(null);
  const [suite, setSuite] = useState<SuiteOverview | null>(null);
  const [campaigns, setCampaigns] = useState<CampaignListItem[]>([]);
  const [activeCampaignDir, setActiveCampaignDir] = useState<string>("");
  const [bundle, setBundle] = useState<CampaignBundlePayload | null>(null);
  const [verdicts, setVerdicts] = useState<VerdictWithExecution[]>([]);
  const [demo, setDemo] = useState<HardPatchDemoResult | null>(null);
  const [diagnostics, setDiagnostics] = useState<DiagnosticsBundle | null>(null);
  const [matrix, setMatrix] = useState<TaskSubjectMatrix | null>(null);
  const [powerTests, setPowerTests] = useState<AdjustedPairedTest[]>([]);
  const [auditChain, setAuditChain] = useState<AuditChainResponse | null>(null);
  const [similarity, setSimilarity] = useState<SubjectSimilarityPair[]>([]);
  const [gates, setGates] = useState<AcceptanceGateReport | null>(null);
  const [portfolioMatrix, setPortfolioMatrix] = useState<PortfolioMatrixReport | null>(null);
  const [stabilityMatrix, setStabilityMatrix] = useState<StabilityMatrixReport | null>(null);
  const [varianceAnova, setVarianceAnova] = useState<VarianceDecompositionReport[]>([]);
  const [subjectProfiles, setSubjectProfiles] = useState<SubjectCapabilityProfile[]>([]);
  const [recovery, setRecovery] = useState<RecoveryReport | null>(null);
  const [launchModalOpen, setLaunchModalOpen] = useState(false);
  const [ociExport, setOciExport] = useState<OciBundleExport | null>(null);
  const [selectedTaskDetail, setSelectedTaskDetail] = useState<Record<string, unknown> | null>(null);
  const [diff, setDiff] = useState<CampaignDiffReport | null>(null);
  const [leakage, setLeakage] = useState<LeakageReport | null>(null);
  const [probes, setProbes] = useState<SandboxSecurityAudit | null>(null);
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const loadCampaign = useCallback(async (dirName: string) => {
    if (!dirName) return;
    setActiveCampaignDir(dirName);
    const [b, v, d, m, p, ac, sim, g, st, va, pr] = await Promise.all([
      observatoryApi.getCampaignBundle(dirName),
      observatoryApi.getCampaignVerdicts(dirName, { limit: 150 }),
      observatoryApi.getDiagnostics(dirName).catch(() => null),
      observatoryApi.getTaskMatrix(dirName).catch(() => null),
      observatoryApi.getPowerAnalysis(dirName).catch(() => []),
      observatoryApi.getAuditChain(dirName).catch(() => null),
      observatoryApi.getSimilarity(dirName).catch(() => []),
      observatoryApi.getGates(dirName).catch(() => null),
      observatoryApi.getStabilityMatrix(dirName).catch(() => null),
      observatoryApi.getVarianceAnova(dirName).catch(() => []),
      observatoryApi.getSubjectProfiles(dirName).catch(() => []),
    ]);
    setBundle(b);
    setVerdicts(v);
    setDiagnostics(d);
    setMatrix(m);
    setPowerTests(p);
    setAuditChain(ac);
    setSimilarity(sim);
    setGates(g);
    setStabilityMatrix(st);
    setVarianceAnova(va);
    setSubjectProfiles(pr);
  }, []);

  const bootstrapView = useCallback(async () => {
    try {
      setErrorMsg(null);
      const [h, s, c, p, pm] = await Promise.all([
        observatoryApi.getHealth(),
        observatoryApi.getSuite("all"),
        observatoryApi.listCampaigns(),
        observatoryApi.getSandboxProbes(),
        observatoryApi.getPortfolioMatrix().catch(() => null),
      ]);
      setHealth(h);
      setSuite(s);
      setCampaigns(c);
      setProbes(p);
      setPortfolioMatrix(pm);
      if (c.length > 0) {
        const preferred =
          c.find((x) => x.dir_name === "acceptance") ?? c[c.length - 1];
        await loadCampaign(preferred.dir_name);
      }
    } catch (err) {
      setErrorMsg(formatErr(err));
    }
  }, [loadCampaign]);

  useEffect(() => {
    void bootstrapView();
  }, [bootstrapView]);

  const withBusy = async (label: string, fn: () => Promise<void>) => {
    setBusy(true);
    setErrorMsg(null);
    setStatusMsg(label);
    try {
      await fn();
      setStatusMsg(null);
    } catch (err) {
      setErrorMsg(formatErr(err));
      setStatusMsg(null);
    } finally {
      setBusy(false);
    }
  };

  const handleRunCampaign = (split: "dev" | "held_out") =>
    withBusy(`Running ${split} campaign...`, async () => {
      const res = await observatoryApi.runCampaign(split);
      const c = await observatoryApi.listCampaigns();
      setCampaigns(c);
      await loadCampaign(res.dir_name);
    });

  const handleTriggerDemo = () =>
    withBusy("Running hard-patch demonstration...", async () => {
      const res = await observatoryApi.runHardPatchDemo();
      setDemo(res);
      const c = await observatoryApi.listCampaigns();
      setCampaigns(c);
      await loadCampaign("hard-patch-demo");
    });

  const handleFilterVerdicts = (opts: {
    subjectId?: string;
    domain?: TaskDomain;
    status?: VerdictStatus;
    falseCompletionOnly?: boolean;
  }) =>
    withBusy("Filtering verdict records...", async () => {
      if (!activeCampaignDir) return;
      const rows = await observatoryApi.getCampaignVerdicts(activeCampaignDir, {
        ...opts,
        limit: 200,
      });
      setVerdicts(rows);
    });

  const handleExport = () =>
    withBusy("Exporting provenance bundle...", async () => {
      if (!activeCampaignDir) return;
      const data = await observatoryApi.exportCampaign(activeCampaignDir);
      const blob = new Blob([JSON.stringify(data, null, 2)], {
        type: "application/json",
      });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${activeCampaignDir}-export.json`;
      a.click();
      URL.revokeObjectURL(url);
    });

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="brand">
          <div className="brand-mark">BO</div>
          <div>
            <h1>Bench Observatory</h1>
            <div className="brand-sub">
              suite={health?.suite_id ?? "loading"} | tasks={health?.task_count ?? 0} | rev=
              {health?.source_revision.slice(0, 8) ?? "..."}
            </div>
          </div>
        </div>
        <div className="topbar-meta">
          <button className="btn" disabled={busy} onClick={() => setLaunchModalOpen(true)}>
            Configure Run
          </button>
          <span className={`pill ${health?.sealed ? "ok" : "warn"}`}>
            {health?.sealed ? "SUITE SEALED" : "UNSEALED"}
          </span>
          <select
            className="select"
            value={activeCampaignDir}
            onChange={(e) => {
              void withBusy("Loading campaign...", () => loadCampaign(e.target.value));
            }}
          >
            {campaigns.length === 0 && <option value="">No campaigns yet</option>}
            {campaigns.map((c) => (
              <option key={c.dir_name} value={c.dir_name}>
                {c.dir_name} ({c.total_tasks} tasks / {c.total_executions} runs)
              </option>
            ))}
          </select>
        </div>
      </header>

      <nav className="nav-tabs">
        {(
          [
            ["overview", "Observatory & Pass@k"],
            ["demo", "Hard-Patch Demo"],
            ["failures", "Failures & Replay"],
            ["paired", "Paired Comparisons"],
            ["diagnostics", "IRT & Pareto"],
            ["power", "FDR & Audit Chain"],
            ["telemetry", "Stability & ANOVA"],
            ["profiles", "Capability Profiles"],
            ["portfolio", "Portfolio Matrix"],
            ["diff", "Campaign Diff"],
            ["catalog", "Suite Catalog"],
            ["oci", "OCI & Sandbox"],
            ["authoring", "Authoring & Seal"],
            ["verification", "Verify & Negative Controls"],
          ] as const
        ).map(([id, label]) => (
          <button
            key={id}
            className={`nav-tab ${tab === id ? "active" : ""}`}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </nav>

      <main className="main-content">
        {statusMsg && <div className="banner info">{statusMsg}</div>}
        {errorMsg && <div className="banner error">{errorMsg}</div>}

        {tab === "overview" && (
          <OverviewView
            bundle={bundle}
            onRunCampaign={handleRunCampaign}
            onExport={handleExport}
            busy={busy}
          />
        )}
        {tab === "demo" && (
          <HardPatchDemoView
            demo={demo}
            onTriggerDemo={handleTriggerDemo}
            busy={busy}
          />
        )}
        {tab === "failures" && (
          <FailuresAndReplayView
            campaignId={activeCampaignDir || null}
            verdicts={verdicts}
            subjects={bundle?.summary.subjects.map((s) => s.subject_id) ?? []}
            onFilter={handleFilterVerdicts}
            onReplay={async (taskId, subjectId, seed) => {
              let out = null;
              await withBusy("Replaying task inside isolated sandbox...", async () => {
                out = await observatoryApi.replayVerdict(
                  activeCampaignDir,
                  taskId,
                  subjectId,
                  seed
                );
              });
              return out;
            }}
            onRejudge={(judgeId) =>
              withBusy(`Running judge-only rejudge (${judgeId})...`, async () => {
                await observatoryApi.rejudgeCampaign(activeCampaignDir, judgeId);
                await loadCampaign(activeCampaignDir);
              })
            }
            busy={busy}
          />
        )}
        {tab === "paired" && (
          <PairedComparisonView summary={bundle?.summary ?? null} />
        )}
        {tab === "diagnostics" && (
          <DiagnosticsView
            diagnostics={diagnostics}
            matrix={matrix}
            onRefresh={() =>
              withBusy("Computing IRT, Pareto & calibration...", async () => {
                if (!activeCampaignDir) return;
                const [d, m] = await Promise.all([
                  observatoryApi.getDiagnostics(activeCampaignDir),
                  observatoryApi.getTaskMatrix(activeCampaignDir),
                ]);
                setDiagnostics(d);
                setMatrix(m);
              })
            }
            busy={busy}
          />
        )}
        {tab === "power" && (
          <AuditAndPowerView
            powerTests={powerTests}
            auditChain={auditChain}
            similarity={similarity}
            gates={gates}
            onRefresh={() =>
              withBusy("Refreshing FDR, audit chain, gates, and similarity...", async () => {
                if (!activeCampaignDir) return;
                const [p, ac, sim, g] = await Promise.all([
                  observatoryApi.getPowerAnalysis(activeCampaignDir),
                  observatoryApi.getAuditChain(activeCampaignDir),
                  observatoryApi.getSimilarity(activeCampaignDir),
                  observatoryApi.getGates(activeCampaignDir),
                ]);
                setPowerTests(p);
                setAuditChain(ac);
                setSimilarity(sim);
                setGates(g);
              })
            }
            busy={busy}
          />
        )}
        {tab === "telemetry" && (
          <TelemetrySummaryView
            bundle={bundle}
            stability={stabilityMatrix}
            variance={varianceAnova}
            verdicts={verdicts}
            onRefresh={() =>
              withBusy("Recomputing task stability and variance ANOVA...", async () => {
                if (!activeCampaignDir) return;
                const [st, va] = await Promise.all([
                  observatoryApi.getStabilityMatrix(activeCampaignDir),
                  observatoryApi.getVarianceAnova(activeCampaignDir),
                ]);
                setStabilityMatrix(st);
                setVarianceAnova(va);
              })
            }
            busy={busy}
          />
        )}
        {tab === "profiles" && (
          <SubjectProfilesView
            profiles={subjectProfiles}
            manifest={bundle?.manifest ?? null}
            onRefresh={() =>
              withBusy("Refreshing capability profiles & provenance...", async () => {
                if (!activeCampaignDir) return;
                const pr = await observatoryApi.getSubjectProfiles(activeCampaignDir);
                setSubjectProfiles(pr);
              })
            }
            busy={busy}
          />
        )}
        {tab === "portfolio" && (
          <PortfolioMatrixView
            matrix={portfolioMatrix}
            bundle={bundle}
            recovery={recovery}
            onRefreshMatrix={() =>
              withBusy("Refreshing longitudinal portfolio matrix...", async () => {
                const pm = await observatoryApi.getPortfolioMatrix();
                setPortfolioMatrix(pm);
              })
            }
            onRecoverActive={() =>
              withBusy("Auditing & recovering JSONL records...", async () => {
                if (!activeCampaignDir) return;
                const rec = await observatoryApi.recoverBundle(activeCampaignDir);
                setRecovery(rec);
                await loadCampaign(activeCampaignDir);
              })
            }
            busy={busy}
          />
        )}
        {tab === "oci" && (
          <OciAndSandboxView
            tasks={suite?.tasks ?? []}
            ociExport={ociExport}
            onInspectOci={(tid) =>
              withBusy(`Exporting OCI config.json for ${tid}...`, async () => {
                const exp = await observatoryApi.getTaskOciExport(tid);
                setOciExport(exp);
              })
            }
            busy={busy}
          />
        )}
        {tab === "catalog" && (
          <SuiteCatalogView
            suite={suite}
            onInspectTask={(taskId) =>
              withBusy(`Loading task ${taskId}...`, async () => {
                const detail = await observatoryApi.getTaskDetail(taskId);
                setSelectedTaskDetail(detail);
              })
            }
          />
        )}
        {tab === "diff" && (
          <CampaignDiffView
            campaigns={campaigns}
            diff={diff}
            onCompare={(base, cand) =>
              withBusy("Comparing campaign bundles...", async () => {
                const rep = await observatoryApi.diffCampaigns(base, cand);
                setDiff(rep);
              })
            }
            busy={busy}
          />
        )}
        {tab === "authoring" && (
          <TaskAuthoringView
            suite={suite}
            leakage={leakage}
            onAuthor={async (draft) => {
              await withBusy("Validating & authoring task bundle...", async () => {
                await observatoryApi.authorTask(draft);
                const s = await observatoryApi.getSuite("all");
                setSuite(s);
              });
            }}
            onSeal={() =>
              withBusy("Cryptographically sealing suite...", async () => {
                await observatoryApi.sealSuite();
                const [s, h] = await Promise.all([
                  observatoryApi.getSuite("all"),
                  observatoryApi.getHealth(),
                ]);
                setSuite(s);
                setHealth(h);
              })
            }
            onAuditLeakage={() =>
              withBusy("Running MinHash & cutoff leakage audit...", async () => {
                const l = await observatoryApi.getLeakageReport();
                setLeakage(l);
              })
            }
            busy={busy}
          />
        )}
        {tab === "verification" && (
          <VerificationAndSecurityView
            bundle={bundle}
            probes={probes}
            onVerify={() =>
              withBusy("Verifying signatures, stats, and decisive re-grading...", async () => {
                await observatoryApi.verifyCampaign(activeCampaignDir);
                await loadCampaign(activeCampaignDir);
              })
            }
            onNegControls={() =>
              withBusy("Running 6 semantic negative controls...", async () => {
                await observatoryApi.runNegativeControls(activeCampaignDir);
                await loadCampaign(activeCampaignDir);
              })
            }
            onRunProbes={() =>
              withBusy("Running inert sandbox security probes...", async () => {
                const p = await observatoryApi.getSandboxProbes();
                setProbes(p);
              })
            }
            busy={busy}
          />
        )}
      </main>
      <TaskDetailModal
        task={selectedTaskDetail}
        onClose={() => setSelectedTaskDetail(null)}
      />
      <LiveCampaignModal
        open={launchModalOpen}
        busy={busy}
        onClose={() => setLaunchModalOpen(false)}
        onLaunch={(split, campaignId) =>
          void withBusy(`Running ${split} campaign (${campaignId})...`, async () => {
            const res = await observatoryApi.runCampaign(split, campaignId);
            const [c, pm] = await Promise.all([
              observatoryApi.listCampaigns(),
              observatoryApi.getPortfolioMatrix().catch(() => null),
            ]);
            setCampaigns(c);
            setPortfolioMatrix(pm);
            await loadCampaign(res.dir_name);
          })
        }
      />
    </div>
  );
};

function formatErr(err: unknown): string {
  if (err instanceof ApiClientError) {
    return `[${err.code} | ${err.category}] ${err.message}`;
  }
  if (err instanceof Error) return err.message;
  return String(err);
}
