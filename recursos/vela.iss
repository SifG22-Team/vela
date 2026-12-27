; El instalador de Windows, con Inno Setup. Uno solo para Intel, AMD y ARM.
;   ISCC /DVersion=0.1.0 /DListo=<carpeta con vela-windows-x64.exe y vela-windows-arm64.exe> recursos\vela.iss
; Instala solo para quien lo abre, sin pedir administrador: así Vela puede actualizarse a sí misma.

#define Clave "51CA9B85-0098-497A-88B7-10E3D8C71273"

[Setup]
AppId={{{#Clave}}
AppName=Vela
AppVersion={#Version}
AppVerName=Vela {#Version}
AppPublisher=SifG22
AppPublisherURL=https://github.com/SifG22-Team/vela
AppSupportURL=https://github.com/SifG22-Team/vela/issues
VersionInfoVersion={#Version}
VersionInfoDescription=Instalador de Vela
DefaultDirName={autopf}\Vela
PrivilegesRequired=lowest
MinVersion=10.0
ArchitecturesAllowed=x64compatible or arm64
ArchitecturesInstallIn64BitMode=x64compatible or arm64
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
CloseApplications=no
ShowLanguageDialog=no
LanguageDetectionMethod=uilanguage
WizardStyle=modern
SetupIconFile=marca\vela.ico
WizardSmallImageFile=marca\instalador.bmp
UninstallDisplayIcon={app}\Vela.exe
UninstallDisplayName=Vela
Compression=lzma2/max
SolidCompression=yes
OutputDir={#Listo}
OutputBaseFilename=Vela-Setup

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Listo}\vela-windows-arm64.exe"; DestDir: "{app}"; DestName: "Vela.exe"; Check: IsArm64; Flags: ignoreversion
Source: "{#Listo}\vela-windows-x64.exe"; DestDir: "{app}"; DestName: "Vela.exe"; Check: not IsArm64; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Vela"; Filename: "{app}\Vela.exe"
Name: "{autodesktop}\Vela"; Filename: "{app}\Vela.exe"; Tasks: escritorio

[Run]
Filename: "{app}\Vela.exe"; Description: "{cm:LaunchProgram,Vela}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\Vela-nueva.exe"
Type: files; Name: "{app}\Vela-anterior.exe"
Type: files; Name: "{app}\.vela-prueba"
Type: filesandordirs; Name: "{userappdata}\Vela"

[Code]
const
  Inicio = 'Software\Microsoft\Windows\CurrentVersion\Run';

{ Está junto al reloj y no tiene ventana que cerrar. Al terminar, Windows retira solo su petición. }
procedure CerrarVela;
var
  Codigo: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM Vela.exe', '', SW_HIDE, ewWaitUntilTerminated, Codigo);
  if Codigo = 0 then
    Sleep(500);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CerrarVela;
  Result := '';
end;

procedure CurUninstallStepChanged(Paso: TUninstallStep);
var
  Orden: String;
begin
  if Paso = usUninstall then
  begin
    CerrarVela;
    { Lo pone la propia app si se activa en sus ajustes. El de otra copia no se toca. }
    if RegQueryStringValue(HKCU, Inicio, 'Vela', Orden) then
      if Pos(Lowercase(ExpandConstant('{app}\')), Lowercase(Orden)) > 0 then
        RegDeleteValue(HKCU, Inicio, 'Vela');
  end;
end;
