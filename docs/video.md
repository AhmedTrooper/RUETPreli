## 90-second video walkthrough

For the recording, open the diagram and run these two commands from the repository root. The replay reads the practice file in place, uses a fresh demo session each time, and sends a second copy of the held transfer to check its saved response. No token is needed.

```bash
curl -fsS -w '\n' https://ruet.ahmedtrooper.me/health
python3 scripts/replay-night-0.py ../BYTECITY_AIHackathon_RUET_CSEFEST_2K27/problem_set/Night_Watch_Night_0.json
```

The replay finishes with `Night 0: 7/7 deliveries matched on graded fields.` The `Extra retry` line is a separate check that the balance stayed at 65,000 Taka.

| On screen | What to say |
|---|---|
| **Opening** · Show the diagram. | “This is Night Watch, a fraud decision service for Byte City Bank. Imagine a transfer arrives twice. The bank must apply its fraud rules without charging the customer twice. And the risk team can change those rules while the night is still running.” |
| **Show health, then point to the queue.** | “First, `/health` shows the service is online. The grader sends events to `/decide`. Each night has its own balances and sequence numbers. If event four arrives before event three, we give three a chance to arrive so we can process them in order.” |
| **Point to the two colored boxes in the middle.** | “The risk team writes its rules in English. DeepSeek translates new rules into conditions that Rust checks and stores. When money goes out, Rust checks the account, reads the transaction history and decides whether to approve, hold or decline. We don’t need a model call for each payment.” |
| **Run the replay; point to `seq 6`.** | “Look at this transfer. The customer had 80,000 Taka. Two logins failed, and their SIM was swapped 15 minutes before they tried to send 15,000. A new rule came in after those logins, but it can still see them. It flags a possible account takeover. We hold the money for an analyst, leaving 65,000 Taka available.” |
| **Point to `Extra retry` and `7/7`.** | “Now we send the same transfer again. The answer is still hold, and the balance is still 65,000. All seven practice deliveries matched. That’s the idea: AI reads the bank’s policy; Rust enforces it and keeps the balance right.” |
