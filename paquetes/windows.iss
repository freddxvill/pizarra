; El instalador de Windows: solo para el usuario, sin permisos de administrador.
; Uso: ISCC /DVersion=1.0.0 /O<carpeta-de-salida> paquetes\windows.iss
; Se guarda en UTF-8 con BOM: sin él, Inno Setup estropea las tildes.
#ifndef Version
  #define Version "0.0.0"
#endif

[Setup]
AppId={{6E0F3B52-3C1D-4B1E-9A54-7D1C5F2A9E31}
AppName=Pizarra
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\Pizarra
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputBaseFilename=pizarra-{#Version}-windows-x64-setup
SetupIconFile=icono.ico
UninstallDisplayIcon={app}\Pizarra.exe
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
ChangesEnvironment=yes

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
es.Agentes=Conectar con los agentes de este equipo (Claude Code, Codex, OpenCode)
en.Agentes=Connect to the agents on this computer (Claude Code, Codex, OpenCode)
es.Orden=Poder usar la orden «pizarra» en la terminal
en.Orden=Add the "pizarra" command to the terminal
es.Conectando=Conectando con los agentes…
en.Conectando=Connecting to the agents…

[Tasks]
Name: "agentes"; Description: "{cm:Agentes}"
Name: "orden"; Description: "{cm:Orden}"
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\target\release\pizarra.exe"; DestDir: "{app}"; DestName: "Pizarra.exe"; Flags: ignoreversion
; La orden va en otra carpeta: es la única que se añade al PATH.
Source: "..\target\release\pizarra-consola.exe"; DestDir: "{app}\bin"; DestName: "pizarra.exe"; Flags: ignoreversion
; Los deja aquí paquetes\licencias.py, antes de hacer el instalador.
Source: "..\target\licencias\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Pizarra"; Filename: "{app}\Pizarra.exe"
Name: "{userdesktop}\Pizarra"; Filename: "{app}\Pizarra.exe"; Tasks: escritorio

[Run]
Filename: "{app}\Pizarra.exe"; Parameters: "--conecta"; StatusMsg: "{cm:Conectando}"; Flags: runhidden; Tasks: agentes
Filename: "{app}\Pizarra.exe"; Description: "{cm:LaunchProgram,Pizarra}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\Pizarra.exe"; Parameters: "--desconecta"; Flags: runhidden; RunOnceId: "agentes"

[Code]
const Entorno = 'Environment';

{ Dónde empieza la carpeta en el PATH del usuario, o 0. }
function Sitio(Todas, Una: String): Integer;
begin
  Result := Pos(';' + Uppercase(Una) + ';', ';' + Uppercase(Todas) + ';');
end;

procedure Quita(Una: String);
var Todas: String; En: Integer;
begin
  if not RegQueryStringValue(HKCU, Entorno, 'Path', Todas) then exit;
  En := Sitio(Todas, Una);
  if En = 0 then exit;
  Todas := ';' + Todas + ';';
  Delete(Todas, En, Length(Una) + 1);
  RegWriteExpandStringValue(HKCU, Entorno, 'Path', Copy(Todas, 2, Length(Todas) - 2));
end;

procedure Pon(Una: String);
var Todas: String;
begin
  if not RegQueryStringValue(HKCU, Entorno, 'Path', Todas) then Todas := '';
  if Sitio(Todas, Una) > 0 then exit;
  if (Todas <> '') and (Todas[Length(Todas)] <> ';') then Todas := Todas + ';';
  RegWriteExpandStringValue(HKCU, Entorno, 'Path', Todas + Una);
end;

procedure CurStepChanged(Paso: TSetupStep);
begin
  if Paso <> ssPostInstall then exit;
  if WizardIsTaskSelected('orden') then Pon(ExpandConstant('{app}\bin')) else Quita(ExpandConstant('{app}\bin'));
end;

procedure CurUninstallStepChanged(Paso: TUninstallStep);
begin
  if Paso = usPostUninstall then Quita(ExpandConstant('{app}\bin'));
end;
