<!-- The greeting at the top right: the first name in lower case and the account photo
     (ProfileMenuView in Views/MainWindow.swift). -->
<script lang="ts">
  import { api, PROFILE_PHOTO_URL, type UserProfile } from "../lib/api";

  let profile = $state<UserProfile | null>(null);
  $effect(() => {
    api.userProfile().then((p) => (profile = p)).catch(() => (profile = null));
  });
</script>

<div class="profile">
  {#if profile?.firstName}
    <span class="name">{profile.firstName.toLowerCase()}</span>
  {/if}
  {#if profile?.hasPhoto}
    <img class="photo" src={PROFILE_PHOTO_URL} alt="" />
  {/if}
</div>

<style>
  .profile {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 8px;
  }
  /* .largeTitle, thin. */
  .name {
    font-size: 26px;
    font-weight: 100;
    color: var(--primary-text);
  }
  .photo {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    object-fit: cover;
    box-shadow: inset 0 0 0 1px var(--primary-text);
    outline: 1px solid var(--primary-text);
    outline-offset: -1px;
  }
</style>
