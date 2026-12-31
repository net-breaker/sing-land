import { Pipe, PipeTransform } from "@angular/core";

function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

@Pipe({ name: "formatTime" })
export class FormatTimePipe implements PipeTransform {
  transform(time: number): string {
    const d = new Date(time);
    if (Number.isNaN(d.getTime())) return "";
    return `${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
  }
}
