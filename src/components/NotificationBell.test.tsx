import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { I18nProvider } from "../i18n";
import { NotificationBell, type DisconnectNotice } from "./NotificationBell";

const notice: DisconnectNotice = {
  id: 1,
  userId: 1001,
  name: "Main",
  username: "fixture_user",
  at: 1_700_000_000_000,
  read: false,
};

describe("NotificationBell", () => {
  it("shows which account disconnected and supports marking read, clearing, and opening accounts", () => {
    const onMarkAllRead = vi.fn();
    const onClear = vi.fn();
    const onOpenAccounts = vi.fn();
    render(
      <I18nProvider language="en">
        <NotificationBell
          items={[notice]}
          onMarkAllRead={onMarkAllRead}
          onClear={onClear}
          onOpenAccounts={onOpenAccounts}
        />
      </I18nProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: "Notifications (1)" }));
    expect(screen.getByRole("dialog", { name: "Notifications" })).toBeInTheDocument();
    expect(screen.getByText("Main got disconnected")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Mark all read" }));
    expect(onMarkAllRead).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(onClear).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Open My accounts" }));
    expect(onOpenAccounts).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog", { name: "Notifications" })).not.toBeInTheDocument();
  });

  it("shows an empty state and hides the unread badge when read", () => {
    render(
      <I18nProvider language="en">
        <NotificationBell
          items={[]}
          onMarkAllRead={() => undefined}
          onClear={() => undefined}
          onOpenAccounts={() => undefined}
        />
      </I18nProvider>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Notifications" }));
    expect(screen.getByText("No notifications yet.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Mark all read" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Clear" })).toBeDisabled();
  });
});
