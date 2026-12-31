import { useCallback, useEffect, useId, useRef, useState } from "react";
import { FormattedMessage, useIntl } from "react-intl";
import type { ConsentStatus } from "../api/dto.generated";
import { mockConsentStorageKey, type createMockCoreApi } from "../api/mock/core-api";
import type { readInventory } from "./inventory";
import styles from "./ConsentSettings.module.css";

export interface ConsentSettingsProps {
  api: ReturnType<typeof createMockCoreApi>;
  inventory: ReturnType<typeof readInventory>;
}

export function ConsentSettings({ api, inventory }: ConsentSettingsProps) {
  const intl = useIntl();
  const headingId = useId();
  const statusId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const [status, setStatus] = useState<ConsentStatus>();
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<"read" | "grant" | "withdraw">();
  const [previewed, setPreviewed] = useState(false);
  const matchesVersion = status?.inventoryVersion === inventory.version;
  const granted = matchesVersion && status.granted;

  function show() {
    if (!dialog.current?.open) {
      dialog.current?.showModal();
      heading.current?.focus();
    }
  }

  const readStatus = useCallback((onboarding: boolean, signal?: AbortSignal) =>
    api.consentStatus().then(current => {
      if (signal?.aborted) return;
      setStatus(current);
      setPreviewed(false);
      setError(previous => previous === "read" ? undefined : previous);
      if (onboarding && (!current.granted || current.inventoryVersion !== inventory.version)) show();
    }, failure => {
      console.error("Could not read mock consent status", failure);
      if (signal?.aborted) return;
      setStatus(undefined);
      setPreviewed(false);
      setError("read");
      if (onboarding) show();
    }), [api, inventory.version]);

  useEffect(() => {
    const lifetime = new AbortController();
    function onStorage(event: StorageEvent) {
      if (event.key !== mockConsentStorageKey && event.key !== null) return;
      if (event.storageArea !== window.localStorage) return;
      api.observeConsentStorageChange(event.newValue);
      void readStatus(false, lifetime.signal);
    }
    window.addEventListener("storage", onStorage);
    void readStatus(true, lifetime.signal);
    return () => {
      lifetime.abort();
      window.removeEventListener("storage", onStorage);
    };
  }, [api, readStatus]);

  async function updateConsent(next: boolean) {
    if (pending || !matchesVersion) return;
    setPending(true);
    setError(undefined);
    setPreviewed(false);
    if (!next) setStatus({ inventoryVersion: inventory.version, granted: false });
    try {
      setStatus(next
        ? await api.giveConsent({ inventoryVersion: inventory.version })
        : await api.withdrawConsent());
    } catch (failure) {
      console.error("Could not update mock consent", failure);
      setError(next ? "grant" : "withdraw");
    } finally {
      setPending(false);
    }
  }

  async function preview() {
    setPreviewed(false);
    try {
      const current = await api.consentStatus();
      setStatus(current);
      setPreviewed(current.granted && current.inventoryVersion === inventory.version);
    } catch (failure) {
      console.error("Could not check mock consent for the simulation", failure);
      setStatus(undefined);
      setError("read");
    }
  }

  return (
    <>
      <button ref={trigger} className={styles.button} type="button" aria-haspopup="dialog" onClick={() => {
        show();
        if (error === "read") void readStatus(false);
      }}>
        <FormattedMessage id="consent.settings" />
      </button>
      <dialog ref={dialog} className={styles.dialog} aria-labelledby={headingId}
        onClose={() => trigger.current?.focus()}>
        <div className={styles.header}>
          <h2 id={headingId} ref={heading} tabIndex={-1}><FormattedMessage id="consent.title" /></h2>
          <button type="button" className={styles.button} onClick={() => dialog.current?.close()}>
            <FormattedMessage id="consent.close" />
          </button>
        </div>
        <p><FormattedMessage id="consent.version" values={{ version: inventory.version }} /></p>
        <p><strong><FormattedMessage id="consent.simulation" /></strong></p>
        <p><FormattedMessage id="consent.authored" /></p>
        <h3><FormattedMessage id="consent.fields" /></h3>
        <p><FormattedMessage id="consent.explicitAction" /></p>
        <ul>
          {inventory.fields.map(({ message, features }) => (
            <li key={message}>
              <FormattedMessage id={message} />{" "}
              <FormattedMessage id="consent.fieldFeatures" values={{
                features: intl.formatList(features.map(({ message, optional }) => {
                  const feature = intl.formatMessage({ id: message });
                  return optional ? intl.formatMessage({ id: "consent.optionalFeature" }, { feature }) : feature;
                })),
              }} />
            </li>
          ))}
        </ul>
        <p><FormattedMessage id="consent.exclusions" /></p>
        <h3><FormattedMessage id="consent.recipientTitle" /></h3>
        <p><FormattedMessage id="consent.recipient" /></p>
        <p><FormattedMessage id="consent.credentials" /></p>
        <h3><FormattedMessage id="consent.retentionTitle" /></h3>
        <p><FormattedMessage id="consent.retention" /></p>
        <p><FormattedMessage id="consent.withdrawal" /></p>
        <p role="status" id={statusId}>
          <FormattedMessage id={pending ? "consent.saving" : error === "withdraw" ? "consent.withdrawError" :
            error ? "consent.error" :
            !matchesVersion ? "consent.unavailable" : granted ? "consent.granted" : "consent.notGranted"} />
          {previewed && <> <FormattedMessage id="consent.previewResult" /></>}
        </p>
        <div className={styles.actions}>
          <button type="button" className={styles.button} disabled={!matchesVersion} aria-disabled={pending || undefined}
            onClick={() => void updateConsent(!granted && error !== "withdraw")}>
            <FormattedMessage id={error === "withdraw" ? "consent.retryWithdrawal" :
              granted ? "consent.withdraw" : "consent.grant"} />
          </button>
          <button type="button" className={styles.button} disabled={pending || !granted}
            aria-describedby={statusId} onClick={() => void preview()}>
            <FormattedMessage id="consent.preview" />
          </button>
        </div>
      </dialog>
    </>
  );
}
