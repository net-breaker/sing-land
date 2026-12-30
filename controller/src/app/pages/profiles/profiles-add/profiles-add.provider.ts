import { Injectable } from "@angular/core";
import { BehaviorSubject } from "rxjs";
import { Profile } from "src/app/core/service/profiles.service";

@Injectable({
  providedIn: "root"
})
export class ProfilesAddProvider {
  private profilesAddBehaviorSubject = new BehaviorSubject<string[] | undefined>(undefined);
  profilesAdd$ = this.profilesAddBehaviorSubject.asObservable();

  private profileEditBehaviorSubject = new BehaviorSubject<Profile | undefined>(undefined);
  profilesEditObservable = this.profileEditBehaviorSubject.asObservable();

  addProfiles(filePaths: string[]) {
    this.profilesAddBehaviorSubject.next(filePaths);
  }

  editProfile(profile: Profile) {
    this.profileEditBehaviorSubject.next(profile);
  }
}
