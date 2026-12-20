
Important implementation order:

I would not start by building the whole bridge immediately.
1. Finish browser rendering and input interaction.
2. Establish a clean browser editor build independent of the HTML5 game package.
3. Implement a small local service with health check and authenticated WebSocket connection.
4. Connect project open/save and directory listing.
5. Add asynchronous import/build jobs with progress events.
6. Integrate the launcher and dedicated Package menu target.
7. Test that normal HTML5 game packages contain no editor GUI or local service dependencies.

One important architectural choice: project variables will live in the main VM instance, not in entity sub-script VMs. That keeps their values shared across the main graph’s events and ticks, while leaving sub-script scopes independent.