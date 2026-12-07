"""Update only the changed SETTINGS slot for PRO0.7, with the journaled updater."""
import argparse
import update_pro06_apps as update

def require_settings_only(items):
    changed = [item["slot"] for item in items if item["before"]["sha256"] != item["after"]["sha256"]]
    if changed != [0]:
        raise ValueError("Only SETTINGS slot0 was reviewed for this update")

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apply",action="store_true")
    parser.add_argument("--expected-plan-sha256")
    parser.add_argument("--port",default="COM5")
    args = parser.parse_args()
    update.OLD = update.ROOT / "artifacts/radio-0.6.3-apps"
    update.OUT = update.ROOT / "artifacts/radio-0.7-apps"
    update.KERNEL = update.ROOT / "artifacts/radio-0.7"
    update.PLAN = update.OUT / "update_plan.json"
    update.JOURNAL = update.OUT / "update_journal.json"
    _, _, items = update.assets()
    require_settings_only(items)
    if args.apply:
        if not args.expected_plan_sha256: parser.error("Exact reviewed plan SHA required")
        update.apply(args.expected_plan_sha256,args.port)
    else:
        update.prepare()

if __name__ == "__main__": main()
