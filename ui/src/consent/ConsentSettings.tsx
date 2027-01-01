import { useCallback, useEffect, useId, useRef, useState } from "react";
import { FormattedMessage, useIntl } from "react-intl";
import type { CoreApi } from "../api/core-api";
import type { ConsentStatus } from "../api/dto.generated";
import { consentInventory as inventory } from "./currentInventory";
import styles from "./ConsentSettings.module.css";

export interface ConsentSettingsProps {
  api: CoreApi;
  mock?: boolean;
  onboard?: boolean;
  subscribeToConsent?: (refresh: () => void) => () => void;
}

export function ConsentSettings({ api, mock, onboard = true, subscribeToConsent }: ConsentSettingsProps) {
  const intl = useIntl();
  const headingId = useId();
  const statusId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const statusRequest = useRef(0);
  const [status, setStatus] = useState<ConsentStatus>();
  const [reading, setReading] = useState(true);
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

  const readStatus = useCallback((onboarding: boolean, signal?: AbortSignal) => {
    const request = ++statusRequest.current;
    return api.consentStatus().then(current => {
      if (signal?.aborted || request !== statusRequest.current) return;
      setStatus(current);
      setPreviewed(false);
      setError(previous => previous === "read" ? undefined : previous);
      if (onboarding && (!current.granted || current.inventoryVersion !== inventory.version)) show();
    }, failure => {
      console.error("Could not read consent status", failure);
      if (signal?.aborted || request !== statusRequest.current) return;
      setStatus(undefined);
      setPreviewed(false);
      setError("read");
      if (onboarding) show();
    }).finally(() => {
      if (!signal?.aborted && request === statusRequest.current) setReading(false);
    });
  }, [api]);

  useEffect(() => {
    const lifetime = new AbortController();
    const unsubscribe = subscribeToConsent?.(() => {
      setReading(true);
      void readStatus(false, lifetime.signal);
    });
    void readStatus(onboard, lifetime.signal);
    return () => {
      lifetime.abort();
      unsubscribe?.();
    };
  }, [onboard, subscribeToConsent, readStatus]);

  async function updateConsent(next: boolean) {
    if (pending || reading || !matchesVersion) return;
    ++statusRequest.current;
    setPending(true);
    setError(undefined);
    setPreviewed(false);
    if (!next) setStatus({ inventoryVersion: inventory.version, granted: false });
    try {
      setStatus(next
        ? await api.giveConsent({ inventoryVersion: inventory.version })
        : await api.withdrawConsent());
      ++statusRequest.current;
      setReading(false);
    } catch (failure) {
      console.error("Could not update consent", failure);
      setError(next ? "grant" : "withdraw");
    } finally {
      setPending(false);
    }
  }

  async function preview() {
    const request = statusRequest.current;
    setPreviewed(false);
    try {
      const current = await api.consentStatus();
      if (request !== statusRequest.current) return;
      setStatus(current);
      setPreviewed(current.granted && current.inventoryVersion === inventory.version);
    } catch (failure) {
      console.error("Could not check mock consent for the simulation", failure);
      if (request !== statusRequest.current) return;
      setStatus(undefined);
      setError("read");
    }
  }

  return (
    <>
      <button ref={trigger} className={styles.button} type="button" aria-haspopup="dialog" onClick={() => {
        show();
        if (!pending) {
          setReading(true);
          void readStatus(false);
        }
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
          <FormattedMessage id={pending ? "consent.saving" : reading ? "consent.checking" :
            error === "withdraw" ? "consent.withdrawError" :
            error ? "consent.error" :
            !matchesVersion ? "consent.unavailable" : granted ? "consent.granted" : "consent.notGranted"} />
          {previewed && <> <FormattedMessage id="consent.previewResult" /></>}
        </p>
        <div className={styles.actions}>
          <button type="button" className={styles.button} disabled={reading || !matchesVersion} aria-disabled={pending || undefined}
            onClick={() => void updateConsent(!granted && error !== "withdraw")}>
            <FormattedMessage id={error === "withdraw" ? "consent.retryWithdrawal" :
              granted ? "consent.withdraw" : "consent.grant"} />
          </button>
          {mock && <button type="button" className={styles.button} disabled={reading || pending || !granted}
            aria-describedby={statusId} onClick={() => void preview()}>
            <FormattedMessage id="consent.preview" />
          </button>}
        </div>
      </dialog>
    </>
  );
}
