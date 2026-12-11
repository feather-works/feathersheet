' Constantes de módulo e Enum (com valor implícito e explícito).
'@espera A1 = 125
'@espera A2 = 2
'@espera A3 = 5
'@espera A4 = Pendente
Option Explicit
Private Const TAXA As Double = 0.25
Public Const ROTULO As String = "Pendente"

Public Enum Situacao
    Ativo = 1
    Inativo
    Pendente = 5
End Enum

Sub Teste()
    Dim s As Situacao
    Range("A1").Value = 100 * (1 + TAXA)
    Range("A2").Value = Inativo
    s = Situacao.Pendente
    Range("A3").Value = s
    If s = Pendente Then Range("A4").Value = ROTULO
End Sub
